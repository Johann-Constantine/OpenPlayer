#[path = "extensions/engine.rs"]
mod engine;
use super::{Action, AppState, Control};
use engine::{Category, Error, Grant, Listener, Operation, Package, Policy, TOOLS};
use serde_json::{Value, json};
use std::{
    io::Read,
    sync::{Arc, Mutex},
};
use tauri::{AppHandle, Manager, State, Window};
use tauri_plugin_dialog::DialogExt;

#[derive(Default)]
pub(super) struct Hub {
    policy: Arc<Mutex<Policy>>,
    listener: Mutex<Option<Listener>>,
    running: Arc<Mutex<()>>,
}

pub(super) fn shutdown(window: &Window) {
    if let Some(hub) = window.try_state::<Hub>()
        && let Ok(mut listener) = hub.listener.lock()
    {
        listener.take();
        if let Ok(mut p) = hub.policy.lock() {
            p.reset();
            p.grants.clear();
        }
    }
}

fn execute(state: &AppState, op: Operation) -> Result<Value, Error> {
    let r = &mut *state
        .runtime
        .try_lock()
        .map_err(|_| "Player busy. Try again.")?;
    let player = r.player.as_mut().ok_or("Player unavailable")?;
    let s = player.monitor();
    let d = &s.details;
    let room = |action: Action| -> Result<bool, Error> {
        if let Some(room) = &r.watch {
            return room.intercept(action).map_err(|_| "Room permission denied");
        }
        Ok(false)
    };
    let busy = "Playback action unavailable";
    match op {
        Operation::Status => {
            return Ok(
                json!({"paused":s.paused,"position":s.position,"duration":s.duration,"speed":d.speed,"hasVideo":s.has_video}),
            );
        }
        Operation::Info => {
            return Ok(json!({"width":d.width,"height":d.height,"fps":d.fps,"bitDepth":d.depth}));
        }
        Operation::Pause(v) => {
            if !room(Action::Pause(v))? {
                player.set_paused(v).map_err(|_| busy)?;
            }
        }
        Operation::Speed(rate) => {
            if !room(Action::Speed(rate))? {
                player.control(Control::Speed(rate)).map_err(|_| busy)?;
            }
        }
        Operation::Rewind(value) | Operation::Seek(value) => {
            let target = if matches!(op, Operation::Rewind(_)) {
                (s.position - value).max(0.)
            } else {
                value
            };
            if !d.seekable || s.duration.is_none_or(|end| target > end) {
                return Err("Time unavailable");
            }
            if !room(Action::Seek(target))? {
                player.seek(target).map_err(|_| busy)?;
            }
        }
        Operation::NextChapter => {
            let target = d
                .next_chapter(s.position)
                .filter(|v| v.is_finite() && *v >= 0. && s.duration.is_some_and(|end| *v <= end))
                .ok_or("No next chapter")?;
            if !d.seekable {
                return Err("Media is not seekable");
            }
            if !room(Action::Seek(target))? {
                player.seek(target).map_err(|_| busy)?;
            }
        }
        Operation::Subtitle(lang) => {
            let id = if lang == "off" {
                None
            } else {
                let aliases: &[&str] = match lang.as_str() {
                    "en" | "eng" => &["en", "eng"],
                    "tr" | "tur" => &["tr", "tur"],
                    "fa" | "fas" | "per" => &["fa", "fas", "per"],
                    _ => &[&lang],
                };
                Some(
                    d.tracks
                        .iter()
                        .find(|t| {
                            t.kind == "sub"
                                && aliases
                                    .iter()
                                    .any(|alias| t.language.eq_ignore_ascii_case(alias))
                        })
                        .ok_or("Subtitle unavailable")?
                        .id,
                )
            };
            player.control(Control::Subtitle(id)).map_err(|_| busy)?;
        }
        Operation::Delay(seconds) => {
            player
                .control(Control::SubtitleDelay(seconds))
                .map_err(|_| busy)?;
        }
    }
    Ok(json!({"accepted":true}))
}

#[tauri::command]
pub(super) async fn extension_hub(
    app: AppHandle,
    hub: State<'_, Hub>,
    action: String,
    name: Option<String>,
    mode: Option<Grant>,
) -> Result<Value, Error> {
    let mut listener = hub.listener.lock().map_err(|_| "Listener unavailable")?;
    let mut secret = None;
    if action == "start" || action == "rotate" {
        let active = listener.as_ref().is_some_and(Listener::live);
        if action == "rotate" && !active {
            return Err("Start a session first");
        }
        if action == "start" && active {
            return Err("Already running");
        }
        let new = Listener::start(
            hub.policy.clone(),
            Arc::new(move |op| execute(&app.state::<AppState>(), op)),
        )?;
        secret = Some(new.secret.clone());
        *listener = Some(new);
    }
    let mut p = hub.policy.lock().map_err(|_| "Permissions unavailable")?;
    match action.as_str() {
        "start" | "rotate" => p.record("MCP", "New credential"),
        "status" => {}
        "stop" => {
            listener.take();
            p.reset();
            p.record("MCP", "Stopped");
        }
        "clear" => p.audit.clear(),
        "revokeAll" => {
            p.grants.clear();
            p.record("Revoked", "All permissions");
        }
        "grant" => {
            let name = name.as_deref().ok_or("Missing permission")?;
            if !name.starts_with("wasm:") && !listener.as_ref().is_some_and(Listener::live) {
                return Err("Start a session first");
            }
            p.grant(name, mode)?;
        }
        _ => return Err("Unknown action"),
    }
    Ok(
        json!({"policy":&*p,"tools":TOOLS,"port":listener.as_ref().filter(|l|l.live()).map(|l|l.port),"secret":secret}),
    )
}

/// No Tauri command ever accepts a local package path. Only the owner's file
/// dialog or bounded JSON from the local catalog may supply module bytes.
#[tauri::command]
pub(super) async fn extension_import(
    app: AppHandle,
    source: Option<String>,
) -> Result<Option<Value>, Error> {
    tauri::async_runtime::spawn_blocking(move || {
        let bytes = match source.as_deref() {
            Some("timeline") => {
                include_bytes!("../../../examples/extensions/timeline.json").to_vec()
            }
            Some("video_info") => {
                include_bytes!("../../../examples/extensions/video_info.json").to_vec()
            }
            Some("subtitle_timing") => {
                include_bytes!("../../../examples/extensions/subtitle_timing.json").to_vec()
            }
            Some(text) => text.as_bytes().to_vec(),
            None => {
                let Some(file) = app
                    .dialog()
                    .file()
                    .set_title("Import OpenPlayer extension")
                    .add_filter("Extension", &["json"])
                    .blocking_pick_file()
                else {
                    return Ok(None);
                };
                let path = file.into_path().map_err(|_| "Select a local JSON file")?;
                let bad = "Select a regular local JSON file";
                if !path.is_absolute()
                    || path.to_string_lossy().starts_with(r"\\")
                    || !path
                        .extension()
                        .is_some_and(|e| e.eq_ignore_ascii_case("json"))
                    || path.is_symlink()
                    || !path.is_file()
                {
                    return Err(bad);
                }
                let mut bytes = Vec::new();
                std::fs::File::open(path)
                    .map_err(|_| bad)?
                    .take(engine::MAX as u64 + 1)
                    .read_to_end(&mut bytes)
                    .map_err(|_| bad)?;
                bytes
            }
        };
        let package = Package::inspect(&bytes)?;
        Ok(Some(
            json!({"identity":package.identity(),"package":package}),
        ))
    })
    .await
    .map_err(|_| "Inspection stopped")?
}

#[tauri::command]
pub(super) async fn extension_run(
    state: State<'_, AppState>,
    hub: State<'_, Hub>,
    source: String,
    reference: Option<i32>,
) -> Result<i32, Error> {
    if std::env::var_os("OPENPLAYER_SAFE_MODE").is_some() {
        return Err("Extensions are disabled in safe mode");
    }
    let p = Package::inspect(source.as_bytes())?;
    let key = format!("wasm:{}", p.identity());
    let args = {
        let mut policy = hub.policy.lock().map_err(|_| "Permissions unavailable")?;
        policy.consume(&key)?;
        let mut runtime = state
            .runtime
            .try_lock()
            .map_err(|_| "Player busy. Try again.")?;
        let s = runtime
            .player
            .as_mut()
            .ok_or("Player unavailable")?
            .monitor();
        let ms = |v: f64| (v * 1000.).round() as i32;
        let d = &s.details;
        match p.category {
            Category::Timeline => (
                ms(s.position),
                ms(s.duration.ok_or("Open a video with known duration")?),
                ms(d.speed),
            ),
            Category::VideoInfo => (
                d.width.ok_or("Open a video")? as i32,
                d.height.ok_or("Open a video")? as i32,
                ms(d.fps.unwrap_or_default()),
            ),
            Category::SubtitleTiming => (
                ms(s.position),
                reference
                    .filter(|v| *v >= 0)
                    .ok_or("Enter a cue timestamp")?,
                ms(d.subtitle_delay),
            ),
        }
    };
    let running = hub.running.clone();
    let task = tauri::async_runtime::spawn_blocking(move || {
        let _guard = running
            .try_lock()
            .map_err(|_| "Another extension is running")?;
        p.run(args)
    });
    let result = match tokio::time::timeout(std::time::Duration::from_millis(500), task).await {
        Ok(Ok(result)) => result,
        _ => Err("Plugin execution stopped"),
    };
    if result.is_err()
        && let Ok(mut policy) = hub.policy.lock()
    {
        policy.grant(&key, None)?
    }
    result
}

pub(crate) fn stdio() -> i32 {
    use std::io::{BufRead, Write};
    let Some(port) = std::env::var("OPENPLAYER_MCP_PORT")
        .ok()
        .and_then(|s| s.parse().ok())
    else {
        return 2;
    };
    let Ok(token) = std::env::var("OPENPLAYER_MCP_TOKEN") else {
        return 2;
    };
    let Ok(rt) = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    else {
        return 1;
    };
    let mut input = std::io::stdin().lock();
    let mut output = std::io::stdout().lock();
    let mut line = Vec::new();
    loop {
        line.clear();
        match input.by_ref().take(8194).read_until(b'\n', &mut line) {
            Ok(0) => return 0,
            Ok(_) if line.last() == Some(&b'\n') => (),
            _ => return 2,
        }
        while line.last().is_some_and(u8::is_ascii_whitespace) {
            line.pop();
        }
        let Ok(reply) = rt.block_on(engine::forward(port, &token, &line)) else {
            return 1;
        };
        if !reply.is_empty()
            && (output.write_all(&reply).is_err()
                || output.write_all(b"\n").is_err()
                || output.flush().is_err())
        {
            return 1;
        }
    }
}
