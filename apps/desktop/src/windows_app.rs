use crate::media_files;
use openplayer_hardware::{Display, DisplayConnection, Hardware, Profile, windows as scanner};
use openplayer_playback::{Control, Decoder, Options, Playback, Player, Presentation};
use serde::Serialize;
use std::{
    path::PathBuf,
    sync::{
        Mutex, MutexGuard,
        atomic::{AtomicU64, Ordering},
    },
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use tauri::{
    Manager, WebviewUrl, WebviewWindowBuilder, Window, WindowEvent, window::WindowBuilder,
};
use tauri_plugin_dialog::DialogExt;
use windows::Win32::UI::WindowsAndMessaging::{SWP_NOACTIVATE, SWP_NOZORDER, SetWindowPos};

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct Snapshot {
    playback: Playback,
    hardware: Hardware,
    display: Option<Display>,
    connected_displays: Vec<DisplayConnection>,
    profile: Profile,
    requested_decoder: Decoder,
    fullscreen: bool,
    maximized: bool,
    pinned: bool,
    hdr_output: bool,
    engine_error: Option<String>,
    profile_error: Option<String>,
}

struct Runtime {
    player: Option<Player>,
    snapshot: Snapshot,
    configuration: Option<Presentation>,
    next_scan: Instant,
}

struct AppState {
    parent: isize,
    runtime: Mutex<Runtime>,
    import_id: AtomicU64,
}

impl AppState {
    fn lock(&self) -> Result<MutexGuard<'_, Runtime>, String> {
        self.runtime
            .lock()
            .map_err(|_| "Playback state is unavailable".into())
    }
}

// WebView2 and mpv both own native child surfaces. An owned transparent
// top-level window lets DWM composite the HUD without reserving video space.
// Keep it in physical client coordinates, including across mixed-DPI moves.
fn align_hud(window: &Window, hud: &tauri::WebviewWindow) -> tauri::Result<()> {
    let pos = window.inner_position()?;
    let size = window.inner_size()?;
    if size.width > 0 && size.height > 0 && !window.is_minimized()? {
        let hwnd = hud.hwnd()?;
        unsafe {
            SetWindowPos(
                hwnd,
                None,
                pos.x,
                pos.y,
                size.width as i32,
                size.height as i32,
                SWP_NOACTIVATE | SWP_NOZORDER,
            )
        }
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    }
    Ok(())
}

impl Runtime {
    fn apply_profile(&mut self) {
        let hardware = self.snapshot.hardware.has_hardware_adapter();
        let decoder = self.snapshot.requested_decoder;
        let display = self.snapshot.display.as_ref();
        let profile = Profile::select(
            display,
            hardware || decoder == Decoder::D3d11va,
            decoder != Decoder::Sw,
        );
        let hdr_output =
            profile.hardware_decode() && display.is_some_and(|display| display.hdr_active);
        let settings = Presentation {
            decoder: if profile.hardware_decode() {
                decoder
            } else {
                Decoder::Sw
            },
            scaler: profile.scaler(),
            hdr_output,
            peak_nits: display.and_then(|display| display.peak_nits),
        };
        let Some(player) = self.player.as_mut() else {
            return;
        };
        let Some(result) = configure_once(&mut self.configuration, settings, |request| {
            player.configure(request).map_err(message)
        }) else {
            return;
        };
        match result {
            Ok(()) => {
                self.snapshot.profile_error = None;
                self.snapshot.profile = profile;
                self.snapshot.hdr_output = hdr_output;
            }
            Err((reason, recovered)) => {
                if recovered {
                    self.snapshot.profile = Profile::Compatibility;
                    self.snapshot.hdr_output = false;
                }
                self.snapshot.profile_error = Some(reason);
            }
        }
    }
}

// Cache the request, including failures. Retrying every display scan would
// restart decoding indefinitely. mpv handles per-file fallbacks itself.
fn configure_once(
    last: &mut Option<Presentation>,
    request: Presentation,
    mut apply: impl FnMut(Presentation) -> Result<(), String>,
) -> Option<Result<(), (String, bool)>> {
    if last.replace(request) == Some(request) {
        return None;
    }
    Some(apply(request).map_err(|error| {
        let safe = Presentation {
            decoder: Decoder::Sw,
            scaler: "bilinear",
            hdr_output: false,
            peak_nits: None,
        };
        if request.decoder == Decoder::Sw {
            return (error, false);
        }
        match apply(safe) {
            Ok(()) => (error, true),
            Err(fallback) => (format!("{error} · Fallback failed ({fallback})"), false),
        }
    }))
}

fn message(error: impl std::fmt::Display) -> String {
    error.to_string()
}

fn video_window(app: &tauri::AppHandle) -> Result<Window, String> {
    app.get_window("main").ok_or("Player closed".into())
}

#[tauri::command]
async fn snapshot(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
) -> Result<Snapshot, String> {
    let window = video_window(&app)?;
    let fullscreen = window.is_fullscreen().map_err(message)?;
    let maximized = window.is_maximized().map_err(message)?;
    let mut runtime = state.lock()?;
    runtime.snapshot.fullscreen = fullscreen;
    runtime.snapshot.maximized = maximized;
    let now = Instant::now();
    if now >= runtime.next_scan {
        runtime.next_scan = now + Duration::from_secs(1);
        let displays = scanner::scan_displays(state.parent);
        runtime.snapshot.display = displays.active;
        runtime.snapshot.connected_displays = displays.connected;
        runtime.apply_profile();
    }
    if let Some(player) = runtime.player.as_mut() {
        runtime.snapshot.playback = player.snapshot();
    }
    Ok(runtime.snapshot.clone())
}

fn with_player<T>(
    state: &AppState,
    action: impl FnOnce(&mut Player) -> Result<T, openplayer_playback::Error>,
) -> Result<T, String> {
    let mut runtime = state.lock()?;
    let error = runtime.snapshot.engine_error.clone();
    let player = runtime
        .player
        .as_mut()
        .ok_or_else(|| error.unwrap_or_else(|| "Playback engine unavailable".into()))?;
    action(player).map_err(message)
}

#[tauri::command]
async fn open_media(path: PathBuf, state: tauri::State<'_, AppState>) -> Result<u64, String> {
    with_player(&state, |player| {
        player.open(&path)?;
        Ok(player.generation())
    })
}

#[tauri::command]
async fn diagnostics(
    state: tauri::State<'_, AppState>,
) -> Result<openplayer_playback::Diagnostics, String> {
    with_player(&state, |player| Ok(player.diagnostics()))
}

#[tauri::command]
async fn toggle_pause(state: tauri::State<'_, AppState>) -> Result<(), String> {
    with_player(&state, Player::toggle_pause)
}

#[tauri::command]
async fn stop(state: tauri::State<'_, AppState>) -> Result<(), String> {
    with_player(&state, Player::stop)
}

#[tauri::command]
async fn seek(position: f64, state: tauri::State<'_, AppState>) -> Result<(), String> {
    with_player(&state, |player| player.seek(position))
}

#[tauri::command]
async fn set_volume(volume: f64, state: tauri::State<'_, AppState>) -> Result<(), String> {
    with_player(&state, |player| player.volume(volume))
}

#[tauri::command]
async fn toggle_mute(state: tauri::State<'_, AppState>) -> Result<(), String> {
    with_player(&state, Player::toggle_mute)
}

#[tauri::command]
async fn open_stream(url: String, state: tauri::State<'_, AppState>) -> Result<u64, String> {
    with_player(&state, |player| {
        player.open_stream(&url)?;
        Ok(player.generation())
    })
}

#[tauri::command]
async fn control(control: Control, state: tauri::State<'_, AppState>) -> Result<(), String> {
    with_player(&state, |player| player.control(control))
}

#[tauri::command]
async fn configure(options: Options, state: tauri::State<'_, AppState>) -> Result<(), String> {
    let mut runtime = state.lock()?;
    if let Some(player) = runtime.player.as_mut() {
        player.apply_options(&options).map_err(message)?;
    }
    runtime.snapshot.requested_decoder = options.decoder;
    runtime.apply_profile();
    Ok(())
}

#[tauri::command]
async fn screenshot(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
) -> Result<String, String> {
    let dir = app
        .path()
        .picture_dir()
        .map_err(message)?
        .join("OpenPlayer");
    std::fs::create_dir_all(&dir).map_err(message)?;
    let time = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(message)?
        .as_millis();
    let path = dir.join(format!("OpenPlayer-{time}.png"));
    with_player(&state, |player| player.screenshot(&path))?;
    Ok(path.display().to_string())
}

#[tauri::command]
async fn window_action(
    action: String,
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
) -> Result<(), String> {
    use tauri_runtime::ResizeDirection::*;
    let window = video_window(&app)?;
    let fullscreen = window.is_fullscreen().map_err(message)?;
    match action.as_str() {
        "fullscreen" => window.set_fullscreen(!fullscreen),
        "minimize" => window.minimize(),
        "maximize" if fullscreen => window.set_fullscreen(false),
        "maximize" if window.is_maximized().map_err(message)? => window.unmaximize(),
        "maximize" => window.maximize(),
        "close" => window.close(),
        "drag" if !fullscreen => window.start_dragging(),
        "pin" => {
            let pinned = !state.lock()?.snapshot.pinned;
            window.set_always_on_top(pinned).map_err(message)?;
            state.lock()?.snapshot.pinned = pinned;
            Ok(())
        }
        direction if !fullscreen => window.start_resize_dragging(match direction {
            "n" => North,
            "s" => South,
            "w" => West,
            "e" => East,
            "ne" => NorthEast,
            "nw" => NorthWest,
            "se" => SouthEast,
            "sw" => SouthWest,
            _ => return Err("Unknown window command".into()),
        }),
        _ => return Ok(()),
    }
    .map_err(message)
}

#[tauri::command]
fn startup_files() -> Vec<PathBuf> {
    std::env::args_os()
        .skip(1)
        .map(PathBuf::from)
        .filter_map(|path| std::path::absolute(path).ok())
        .collect()
}

#[tauri::command]
async fn import_files(
    app: tauri::AppHandle,
    paths: Vec<PathBuf>,
    siblings: bool,
    id: u64,
) -> Result<media_files::Import, String> {
    tauri::async_runtime::spawn_blocking(move || {
        media_files::import(paths, siblings, id, &app.state::<AppState>().import_id)
    })
    .await
    .map_err(message)?
}

#[tauri::command]
fn cancel_import(id: u64, state: tauri::State<'_, AppState>) {
    state.import_id.fetch_max(id, Ordering::Relaxed);
}

#[tauri::command]
async fn save_playlist(app: tauri::AppHandle, paths: Vec<PathBuf>) -> Result<bool, String> {
    let Some(target) = app
        .dialog()
        .file()
        .add_filter("Playlist", &["m3u8"])
        .set_file_name("OpenPlayer.m3u8")
        .blocking_save_file()
    else {
        return Ok(false);
    };
    let path = target.into_path().map_err(message)?;
    if !path
        .extension()
        .is_some_and(|s| s.eq_ignore_ascii_case("m3u8"))
    {
        return Err("Select an .m3u8 filename".into());
    }
    let contents = media_files::encode_playlist(&path, paths)?;
    std::fs::write(path, contents).map_err(message)?;
    Ok(true)
}

#[tauri::command]
fn repository(releases: bool) -> Result<(), String> {
    let url = if releases {
        "https://github.com/Johann-Constantine/OpenPlayer/releases"
    } else {
        "https://github.com/Johann-Constantine/OpenPlayer"
    };
    std::process::Command::new("explorer.exe")
        .arg(url)
        .spawn()
        .map_err(message)?;
    Ok(())
}

fn library_location() -> std::io::Result<PathBuf> {
    if let Some(path) = std::env::var_os("OPENPLAYER_MPV_DLL") {
        return Ok(path.into());
    }
    let executable = std::env::current_exe()?;
    let dll = executable.with_file_name("mpv-2.dll");
    let alternate = executable.with_file_name("libmpv-2.dll");
    if !dll.is_file() && alternate.is_file() {
        return Ok(alternate);
    }
    Ok(dll)
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let window = WindowBuilder::new(app, "main")
                .title("OpenPlayer")
                .decorations(false)
                .shadow(false)
                .inner_size(1140.0, 780.0)
                .min_inner_size(640.0, 480.0)
                .visible(false)
                .build()?;
            let parent = window.hwnd()?.0 as isize;
            let library = library_location()?;
            let (player, engine_error) = if library.is_absolute() {
                match Player::new(&library, parent) {
                    Ok(player) => (Some(player), None),
                    Err(error) => (None, Some(error.to_string())),
                }
            } else {
                (
                    None,
                    Some("OPENPLAYER_MPV_DLL must contain an absolute DLL path".into()),
                )
            };
            let displays = scanner::scan_displays(parent);
            let mut runtime = Runtime {
                player,
                snapshot: Snapshot {
                    playback: Playback::default(),
                    hardware: scanner::scan(),
                    display: displays.active,
                    connected_displays: displays.connected,
                    profile: Profile::Compatibility,
                    requested_decoder: Decoder::Auto,
                    fullscreen: false,
                    maximized: false,
                    pinned: false,
                    hdr_output: false,
                    engine_error,
                    profile_error: None,
                },
                configuration: None,
                next_scan: Instant::now(),
            };
            runtime.apply_profile();
            app.manage(AppState {
                parent,
                runtime: Mutex::new(runtime),
                import_id: AtomicU64::new(0),
            });
            let hud = WebviewWindowBuilder::new(app, "hud", WebviewUrl::App("index.html".into()))
                .title("OpenPlayer")
                .decorations(false)
                .transparent(true)
                .shadow(false)
                .owner_raw(window.hwnd()?)
                .skip_taskbar(true)
                .resizable(false)
                .visible(false)
                .build()?;
            let host = window.clone();
            let overlay = hud.clone();
            window.on_window_event(move |event| {
                if matches!(
                    event,
                    WindowEvent::Moved(_)
                        | WindowEvent::Resized(_)
                        | WindowEvent::ScaleFactorChanged { .. }
                ) && let Err(error) = align_hud(&host, &overlay)
                {
                    eprintln!("HUD layout failed: {error}");
                }
                if matches!(event, WindowEvent::Focused(true))
                    && !host.is_minimized().unwrap_or(true)
                {
                    let _ = overlay.set_focus();
                }
            });
            let owner = window.clone();
            hud.on_window_event(move |event| {
                if matches!(event, WindowEvent::CloseRequested { .. }) {
                    let _ = owner.close();
                }
            });
            window.show()?;
            align_hud(&window, &hud)?;
            hud.show()?;
            hud.set_focus()?;
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            snapshot,
            open_media,
            open_stream,
            diagnostics,
            toggle_pause,
            stop,
            seek,
            set_volume,
            toggle_mute,
            control,
            configure,
            screenshot,
            window_action,
            startup_files,
            import_files,
            cancel_import,
            save_playlist,
            repository
        ])
        .run(tauri::generate_context!())
        .expect("OpenPlayer could not start");
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn failed_profile_falls_back_once_and_retries_on_preference_change() {
        let mut last = None;
        let request = Presentation {
            decoder: Decoder::Auto,
            scaler: "bicubic",
            hdr_output: false,
            peak_nits: None,
        };
        let mut calls = Vec::new();
        let result = configure_once(&mut last, request, |p| {
            calls.push(p.decoder);
            if p.decoder == Decoder::Auto {
                Err("unavailable".into())
            } else {
                Ok(())
            }
        });
        assert_eq!(calls, [Decoder::Auto, Decoder::Sw]);
        assert_eq!(result, Some(Err(("unavailable".into(), true))));
        assert_eq!(
            configure_once(&mut last, request, |_| panic!("unexpected retry")),
            None
        );
        let software = Presentation {
            decoder: Decoder::Sw,
            ..request
        };
        assert_eq!(
            configure_once(&mut last, software, |_| Ok(())),
            Some(Ok(()))
        );
        assert_eq!(configure_once(&mut last, request, |_| Ok(())), Some(Ok(())));
    }
}
