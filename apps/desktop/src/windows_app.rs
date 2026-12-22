#[path = "capture.rs"]
mod capture;
#[path = "extensions.rs"]
pub(crate) mod extensions;
#[path = "media_tools.rs"]
mod media_tools;
#[path = "watch.rs"]
mod watch;
use crate::{discovery, media_files};
use openplayer_hardware::{
    Display, Hardware, Media, Output, Plan, Profile, Rect, Target, offscreen, windows as scanner,
};
use openplayer_playback::{
    Configuration, Control, Decoder, Options, Playback, Player, Presentation,
    effects::{Effects, Provider},
    enhancement::{Guard, Platform, Report},
};
use openplayer_watch::{Action, Session};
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
    #[serde(skip_serializing_if = "Option::is_none")]
    watch: Option<openplayer_watch::View>,
    analysis: Option<openplayer_playback::analysis::Analysis>,
    exclusive: bool,
    exporting: bool,
    gpu_preference: String,
    gpu_requested: Option<String>,
    gpu_message: Option<String>,
    renderer_index: Option<usize>,
    renderer_evidence: &'static str,
    playback: Playback,
    enhancement: Report,
    #[serde(skip_serializing_if = "Option::is_none")]
    hardware: Option<Hardware>,
    revision: u64,
    active_index: Option<usize>,
    scan: discovery::Metrics,
    plan: Plan,
    apply_ms: Option<f64>,
    display: Option<Display>,
    #[serde(skip_serializing_if = "Option::is_none")]
    connected_displays: Option<Vec<Display>>,
    profile: Profile,
    requested_decoder: Decoder,
    fullscreen: bool,
    maximized: bool,
    pinned: bool,
    hdr_output: Option<bool>,
    engine_error: Option<String>,
    profile_error: Option<String>,
}

struct Runtime {
    watch: Option<Session>,
    watch_id: u64,
    player: Option<Player>,
    snapshot: Snapshot,
    configuration: Configuration,
    guard: Guard,
    previous: Option<Guard>,
    effects_ticket: u64,
    trace: Option<crate::benchmark::Trace>,
    hardware: Hardware,
    displays: Vec<Display>,
    target: Target,
    offscreen_since: Option<Instant>,
    global: Decoder,
    tuning: Tuning,
}

struct AppState {
    library: PathBuf,
    gpu_path: PathBuf,
    parent: isize,
    discovery: discovery::Discovery,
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

#[derive(Clone, Copy, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Override {
    decoder: Decoder,
    output: Output,
    #[serde(default)]
    tone: openplayer_playback::Tone,
    #[serde(default)]
    peak: u32,
}

#[derive(Default, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Tuning {
    output: Output,
    #[serde(default)]
    tone: openplayer_playback::Tone,
    #[serde(default)]
    peak: u32,
    overrides: std::collections::BTreeMap<String, Override>,
}

impl Tuning {
    fn resolve(&self, global: Decoder, display: Option<&Display>) -> Override {
        display
            .and_then(|d| d.key.as_ref())
            .and_then(|key| self.overrides.get(key))
            .copied()
            .unwrap_or(Override {
                decoder: global,
                output: self.output,
                tone: self.tone,
                peak: self.peak,
            })
    }
}

impl Runtime {
    fn refresh_display(&mut self, report: Option<discovery::Report>, rect: Option<Rect>) -> bool {
        let now = Instant::now();
        if let Some(report) = report {
            // Allow one transient empty read during a hot-plug, but never
            // keep PQ or a monitor override indefinitely on a vanished target.
            if self.snapshot.scan.stale && report.metrics.stale && !self.displays.is_empty() {
                self.displays.clear();
                self.snapshot.revision += 1;
            }
            self.snapshot.scan = report.metrics;
            if !self.snapshot.scan.stale
                && (self.hardware != report.hardware || self.displays != report.displays)
            {
                if self.hardware != report.hardware {
                    self.configuration.retry();
                }
                self.hardware = report.hardware;
                self.displays = report.displays;
                self.snapshot.revision += 1;
            }
        }
        let index = self.target.select(&self.displays, rect, now);
        let display = index.map(|i| &self.displays[i]);
        if display != self.snapshot.display.as_ref() {
            self.snapshot.display = display.cloned();
            self.configuration.retry();
        }
        self.snapshot.active_index = index;
        if rect.is_some_and(|r| offscreen(&self.displays, r)) {
            let since = self.offscreen_since.get_or_insert(now);
            if since.elapsed() >= Duration::from_millis(800) {
                self.offscreen_since = None;
                return true;
            }
        } else {
            self.offscreen_since = None;
        }
        false
    }

    fn apply_profile(&mut self) {
        let s = &mut self.snapshot;
        let display = s.display.as_ref();
        let choice = self.tuning.resolve(self.global, display);
        s.requested_decoder = choice.decoder;
        let v = &s.playback.details;
        let media = Media {
            size: v
                .width
                .zip(v.height)
                .and_then(|(w, h)| Some((w.try_into().ok()?, h.try_into().ok()?))),
            fps: v.fps,
            codec: v.codec.as_deref(),
            depth: v.depth,
            transfer: v.transfer.as_deref(),
            primaries: v.primaries.as_deref(),
        };
        let media = if s.playback.has_video {
            media
        } else {
            Media::default()
        };
        s.plan = self.hardware.plan(
            display,
            media,
            choice.decoder == Decoder::Sw,
            choice.output,
            s.scan.battery == Some(true),
        );
        let mut request = Presentation {
            decoder: if s.plan.software {
                Decoder::Sw
            } else {
                choice.decoder
            },
            scaler: s.plan.scaler,
            display_motion: None,
            hdr_output: s.plan.hdr,
            effects: Default::default(),
            filter: Default::default(),
            peak_nits: s.plan.peak,
            tone: choice.tone,
        };
        let Some(player) = self.player.as_mut() else {
            return;
        };
        // Evaluate Stage 3 policy for a potential PQ signal separately. Source
        // metadata stays unchanged, including after a successful conversion.
        let pq = self.hardware.plan(
            display,
            Media {
                transfer: Some("pq"),
                primaries: Some("bt.2020"),
                ..media
            },
            choice.decoder == Decoder::Sw,
            choice.output,
            s.scan.battery == Some(true),
        );
        let luid = player.renderer_luid();
        s.renderer_index = if s.scan.stale {
            None
        } else {
            self.hardware.renderer(luid, player.renderer_pci())
        };
        s.renderer_evidence = match (s.renderer_index, luid) {
            (Some(_), Some(_)) => "D3D11 LUID",
            (Some(_), None) => "Unique renderer PCI IDs",
            _ => "Unconfirmed",
        };
        let adapter = s.renderer_index.and_then(|i| self.hardware.graphics.get(i));
        let memory = s
            .renderer_index
            .and_then(|i| s.scan.budgets.get(i).copied().flatten())
            .or(s.scan.memory);
        let vendor = adapter.map(|a| a.vendor_id);
        let mut isolated = Guard::default();
        let guard = if s.exclusive {
            &mut isolated
        } else {
            &mut self.guard
        };
        let base = request;
        let platform = Platform {
            vendor,
            display: (s.revision, s.active_index),
            refresh: display.and_then(|d| d.refresh_hz),
            hdr_ready: pq.hdr && display.is_some_and(|d| d.hdr_supported == Some(true)),
            hdr_peak: pq.peak,
            memory,
            reserved_mib: 0,
            confirmed: false,
            nvidia_installed: self
                .hardware
                .graphics
                .iter()
                .any(|a| a.local() && a.vendor_id == 0x10de),
            hardware: self
                .hardware
                .graphics
                .iter()
                .any(|a| !a.software && !a.remote),
            battery: s.scan.battery == Some(true),
        };
        s.enhancement = guard.plan(player, &mut request, platform);
        // Keep a qualified route alive during preflight. Re-plan it with current
        // source, power, pressure and display evidence rather than replaying a
        // potentially stale presentation. Decoder transitions must still run.
        let held = !s.exclusive && self.previous.is_some() && s.enhancement.hold_previous();
        if held {
            request = base;
            if let Some(prior) = self.previous.as_mut() {
                let live = prior.plan(player, &mut request, platform);
                s.enhancement.order = live.order;
                s.enhancement.observed = live.observed;
                s.enhancement.route =
                    "New request on hold. Previous settings remain subject to playback protection.";
            }
        }
        if request.filter.provider().hdr() && request.hdr_output {
            s.plan = pq;
        }
        // A luminance override must never enable HDR or change the Windows desktop.
        if request.hdr_output && choice.peak > 0 {
            request.peak_nits = Some(choice.peak);
            s.plan.peak = request.peak_nits;
        }
        let start = Instant::now();
        let old = self.configuration.applied;
        let result = self.configuration.reconcile(request, player);
        if !held
            && !s.exclusive
            && (result.as_ref().is_none_or(Result::is_ok) || old != self.configuration.applied)
        {
            self.previous = None;
        }
        if let Some(result) = result {
            s.apply_ms = Some(start.elapsed().as_secs_f64() * 1000.);
            if result.is_err() && request.display_motion.is_some() {
                self.guard.display_rejected();
            }
            if result.is_err() && request.filter.provider() != Provider::Off {
                self.guard.provider_rejected();
            }
            s.profile_error = result.err();
        }
        s.enhancement.effective = self.configuration.applied.map(|v| Effects {
            provider: v.filter.provider(),
            ..v.effects
        });
        if s.enhancement.effective
            != Some(Effects {
                provider: request.filter.provider(),
                ..request.effects
            })
        {
            s.enhancement.status = "Failed";
            s.enhancement.reason = "The renderer rejected this change. Check playback diagnostics.";
            s.enhancement.order.clear();
            s.enhancement.observed.clear();
        }
        s.enhancement
            .reconcile_state(self.configuration.applied, self.effects_ticket);
        if let Some(applied) = self.configuration.applied {
            s.hdr_output = Some(applied.hdr_output);
            if applied == request {
                s.profile = s.plan.profile;
            } else if applied == Presentation::SAFE {
                s.profile = Profile::Compatibility;
            }
        } else {
            s.hdr_output = None;
        }
    }
}

#[tauri::command]
async fn set_effects(
    ticket: u64,
    generation: u64,
    effects: Effects,
    processing: Option<openplayer_playback::motion::Processing>,
    bypass: bool,
    retry: bool,
    state: tauri::State<'_, AppState>,
) -> Result<(), String> {
    let mut runtime = state.lock()?;
    if (effects != Effects::ORIGINAL || processing.is_some_and(|o| o.display_motion))
        && std::env::var_os("OPENPLAYER_SAFE_MODE").is_some()
    {
        return Err("Enhancements disabled by OPENPLAYER_SAFE_MODE".into());
    }
    if runtime
        .player
        .as_ref()
        .is_none_or(|p| p.generation() != generation)
    {
        return Ok(());
    }
    effects.validate()?;
    if effects.provider == Provider::Motion && processing.is_some_and(|o| o.display_motion) {
        return Err("Choose one motion engine.".into());
    }
    let mut candidate = runtime.guard.clone();
    candidate.processing(processing.unwrap_or_default())?;
    candidate.request(generation, effects, bypass, retry)?;
    let old = std::mem::replace(&mut runtime.guard, candidate);
    // An explicit change to Auto must not keep a previous CPU route running.
    let automatic_motion = effects.provider == Provider::Motion
        && processing.unwrap_or_default().engine == openplayer_playback::motion::Engine::Auto;
    if automatic_motion
        || bypass
        || runtime.snapshot.exclusive
        || is_isolated(runtime.configuration.applied)
    {
        runtime.previous = None;
    } else if runtime.previous.is_none() {
        runtime.previous = Some(old);
    }
    if let Some(trace) = &runtime.trace {
        trace.mark("effects");
    }
    runtime.effects_ticket = ticket;
    if retry {
        runtime.configuration.retry();
    }
    runtime.apply_profile();
    Ok(())
}

#[tauri::command]
async fn compare_frame(
    ticket: u64,
    generation: u64,
    reference: openplayer_playback::Comparison,
    state: tauri::State<'_, AppState>,
) -> Result<tauri::ipc::Response, String> {
    let mut runtime = state.lock()?;
    if ticket != runtime.effects_ticket {
        return Err("Settings changed. Wait for the new picture and retry.".into());
    }
    let target = runtime
        .configuration
        .applied
        .ok_or("No renderer configuration")?;
    let player = runtime
        .player
        .as_mut()
        .filter(|p| p.generation() == generation)
        .ok_or("Video changed")?;
    let pair = player.compare_to(target, reference);
    if pair.is_err() {
        runtime.configuration.retry();
        runtime.apply_profile();
    }
    let (before, after) = pair?;
    let mut bytes = Vec::with_capacity(before.len() + after.len() + 4);
    bytes.extend_from_slice(&(before.len() as u32).to_le_bytes());
    bytes.extend(before);
    bytes.extend(after);
    Ok(tauri::ipc::Response::new(bytes))
}

#[tauri::command]
fn rescan_hardware() {
    discovery::rescan();
}

#[tauri::command]
async fn retry_profile(state: tauri::State<'_, AppState>) -> Result<(), String> {
    let mut runtime = state.lock()?;
    runtime.configuration.retry();
    runtime.apply_profile();
    Ok(())
}

fn message(error: impl std::fmt::Display) -> String {
    error.to_string()
}

fn video_window(app: &tauri::AppHandle) -> Result<Window, String> {
    app.get_window("main").ok_or("Player closed".into())
}

#[tauri::command]
async fn snapshot(
    analyze: Option<bool>,
    revision: Option<u64>,
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
) -> Result<Snapshot, String> {
    let window = video_window(&app)?;
    let fullscreen = window.is_fullscreen().map_err(message)?;
    let maximized = window.is_maximized().map_err(message)?;

    let rect = scanner::window_rect(state.parent);
    let report = state.discovery.take();
    let mut runtime = state.lock()?;
    runtime.snapshot.fullscreen = fullscreen;
    runtime.snapshot.maximized = maximized;
    let recover = runtime.refresh_display(report, rect);
    if let Some(player) = runtime.player.as_mut() {
        runtime.snapshot.playback = player.snapshot();
    }
    runtime.apply_profile();
    let mut result = runtime.snapshot.clone();
    result.watch = runtime.watch.as_ref().map(Session::view);
    if let Some(room) = &result.watch
        && room.linked
    {
        result.playback.details.speed = room.board.line.rate;
    }
    result.analysis = runtime
        .player
        .as_mut()
        .and_then(|p| p.analysis(analyze == Some(true) && !result.exclusive));
    if let Some(trace) = runtime.trace.as_mut() {
        trace.sample(&result.playback, &result.enhancement);
    }
    // Send the capability matrix and enabled-display list only when changed.
    if revision != Some(result.revision) {
        result.hardware = Some(runtime.hardware.clone());
        result.connected_displays = Some(runtime.displays.clone());
    }
    drop(runtime);
    if recover {
        discovery::recover(state.parent, fullscreen);
    }
    Ok(result)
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
    if let Some(trace) = &state.lock()?.trace {
        trace.mark("open");
    }
    with_player(&state, |player| {
        player.open(&path)?;
        Ok(player.generation())
    })
}

#[tauri::command]
async fn diagnostics(
    inspect: Option<bool>,
    state: tauri::State<'_, AppState>,
) -> Result<openplayer_playback::Diagnostics, String> {
    with_player(&state, |player| {
        Ok(player.diagnostics(inspect == Some(true)))
    })
}

#[tauri::command]
async fn toggle_pause(state: tauri::State<'_, AppState>) -> Result<(), String> {
    let mut r = state.lock()?;
    if let Some(w) = &r.watch
        && w.intercept(Action::Pause(!w.view().board.line.paused))?
    {
        return Ok(());
    }
    r.player
        .as_mut()
        .ok_or("Playback engine unavailable")?
        .toggle_pause()
        .map_err(message)
}

#[tauri::command]
async fn stop(state: tauri::State<'_, AppState>) -> Result<(), String> {
    with_player(&state, Player::stop)
}

#[tauri::command]
async fn seek(
    generation: Option<u64>,
    position: f64,
    state: tauri::State<'_, AppState>,
) -> Result<(), String> {
    if let Some(trace) = &state.lock()?.trace {
        trace.mark("seek");
    }
    let r = &mut *state.lock()?;
    let player = r.player.as_mut().ok_or("Playback engine unavailable")?;
    if generation.is_some_and(|g| g != player.generation()) {
        return Err("Video changed".into());
    }
    if let Some(w) = &r.watch
        && w.intercept(Action::Seek(position))?
    {
        return Ok(());
    }
    player.seek(position).map_err(message)
}

#[tauri::command]
async fn set_volume(
    restore: Option<bool>,
    volume: f64,
    state: tauri::State<'_, AppState>,
) -> Result<(), String> {
    with_player(&state, |player| {
        if restore == Some(true) {
            player.restore_volume(volume)
        } else {
            player.volume(volume)
        }
    })
}

#[tauri::command]
async fn toggle_mute(muted: Option<bool>, state: tauri::State<'_, AppState>) -> Result<(), String> {
    with_player(&state, |p| match muted {
        Some(m) => p.set_mute(m),
        None => p.toggle_mute(),
    })
}

#[tauri::command]
async fn open_stream(url: String, state: tauri::State<'_, AppState>) -> Result<u64, String> {
    with_player(&state, |player| {
        player.open_stream(&url)?;
        Ok(player.generation())
    })
}

#[tauri::command]
async fn control(
    generation: Option<u64>,
    control: Control,
    state: tauri::State<'_, AppState>,
) -> Result<(), String> {
    let r = &mut *state.lock()?;
    let player = r.player.as_mut().ok_or("Playback engine unavailable")?;
    if generation.is_some_and(|g| g != player.generation()) {
        return Err("Video changed".into());
    }
    if r.watch.is_some() && matches!(control, Control::ReplayLine) {
        return Err("Use the shared timeline to seek during Watch Together.".into());
    }
    if let (Some(w), Control::Speed(rate)) = (&r.watch, &control)
        && w.intercept(Action::Speed(*rate))?
    {
        return Ok(());
    }
    player.control(control).map_err(message)
}

#[tauri::command]
async fn configure(
    tuning: Tuning,
    options: Options,
    state: tauri::State<'_, AppState>,
) -> Result<(), String> {
    let mut runtime = state.lock()?;
    let invalid_peak = |n: u32| n != 0 && !(100..=10000).contains(&n);
    if invalid_peak(tuning.peak)
        || tuning.overrides.values().any(|o| invalid_peak(o.peak))
        || tuning.overrides.len() > 128
        || tuning
            .overrides
            .keys()
            .any(|k| k.len() != 64 || !k.bytes().all(|b| b.is_ascii_hexdigit()))
    {
        return Err("Invalid display preferences".into());
    }
    if let Some(player) = runtime.player.as_mut() {
        player.apply_options(&options).map_err(message)?;
    }
    runtime.global = options.decoder;
    runtime.tuning = tuning;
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

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Calibration {
    #[serde(flatten)]
    test: openplayer_playback::calibration::Measurement,
    cpu_percent: Option<f64>,
    working_mib: Option<usize>,
}
fn process_sample() -> (Option<u64>, Option<usize>) {
    use windows::Win32::{
        Foundation::FILETIME,
        System::{
            ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS},
            Threading::{GetCurrentProcess, GetProcessTimes},
        },
    };
    let ticks = |t: FILETIME| (u64::from(t.dwHighDateTime) << 32) | u64::from(t.dwLowDateTime);
    let [mut start, mut end, mut kernel, mut user] = [FILETIME::default(); 4];
    let mut mem = PROCESS_MEMORY_COUNTERS::default();
    let size = std::mem::size_of_val(&mem) as u32;
    // SAFETY: current process pseudo-handle, SDK-sized stack outputs.
    unsafe {
        let p = GetCurrentProcess();
        let cpu = GetProcessTimes(p, &mut start, &mut end, &mut kernel, &mut user)
            .ok()
            .map(|_| ticks(kernel) + ticks(user));
        (
            cpu,
            K32GetProcessMemoryInfo(p, &mut mem, size)
                .as_bool()
                .then_some(mem.WorkingSetSize >> 20),
        )
    }
}

#[tauri::command]
async fn calibrate(state: tauri::State<'_, AppState>) -> Result<Calibration, String> {
    use std::sync::atomic::AtomicBool;
    static RUNNING: AtomicBool = AtomicBool::new(false);
    let path = state.library.clone();
    {
        let runtime = state.lock()?;
        let s = &runtime.snapshot;
        if s.exclusive || (s.playback.has_video && !s.playback.paused) {
            return Err("Pause playback and exit experimental mode before optimizing.".into());
        }
    }
    if RUNNING.swap(true, Ordering::AcqRel) {
        return Err("Calibration is already running.".into());
    }
    tauri::async_runtime::spawn_blocking(move || {
        struct Reset;
        impl Drop for Reset {
            fn drop(&mut self) {
                RUNNING.store(false, Ordering::Release);
            }
        }
        let _reset = Reset;
        let start = Instant::now();
        let before = process_sample().0;
        let test = Player::calibrate(&path)?;
        let (after, working_mib) = process_sample();
        let elapsed = start.elapsed().as_secs_f64();
        let cpu_percent = before.zip(after).and_then(|(a, b)| {
            Some(
                b.checked_sub(a)? as f64
                    / 100000.
                    / elapsed
                    / std::thread::available_parallelism().ok()?.get() as f64,
            )
        });
        Ok(Calibration {
            test,
            cpu_percent,
            working_mib,
        })
    })
    .await
    .map_err(message)?
}

#[tauri::command]
fn exclusive(enabled: bool, state: tauri::State<'_, AppState>) -> Result<(), String> {
    if cfg!(feature = "distribution") {
        return Err("Unavailable in the distributed build".into());
    }
    let mut runtime = state.lock()?;
    if runtime.snapshot.exporting {
        return Err("Wait for the external render to finish.".into());
    }
    if enabled && std::env::var_os("OPENPLAYER_SAFE_MODE").is_some() {
        return Err("Experimental mode is disabled in Safe Mode.".into());
    }
    runtime.snapshot.exclusive = enabled;
    runtime.configuration.retry();
    runtime.apply_profile();
    if enabled && !is_isolated(runtime.configuration.applied) {
        runtime.snapshot.exclusive = false;
        runtime.apply_profile();
        return Err("Could not disable the current effects. Rendering was not started.".into());
    }
    Ok(())
}
fn is_isolated(config: Option<Presentation>) -> bool {
    config.is_some_and(|v| {
        v.effects == Effects::ORIGINAL
            && v.filter.provider() == Provider::Off
            && v.display_motion.is_none()
    })
}

fn render_arguments(
    input: &std::path::Path,
    output: &std::path::Path,
    scale: u32,
) -> Result<Vec<std::ffi::OsString>, String> {
    if !matches!(scale, 50 | 75 | 100)
        || !input.is_absolute()
        || !output.is_absolute()
        || !input.is_file()
        || output.exists()
        || output
            .extension()
            .is_none_or(|v| !v.eq_ignore_ascii_case("mkv"))
        || [input, output].iter().any(|p| {
            let s = p.to_string_lossy();
            s.starts_with(r"\\") || s.contains(['*', '?']) || s.chars().skip(2).any(|c| c == ':')
        })
    {
        return Err("Choose a local video, supported scale and new MKV file.".into());
    }
    Ok(vec![
        input.into(),
        "--stages".into(),
        "nr".into(),
        "--passes".into(),
        "1".into(),
        "--processing-scale".into(),
        scale.to_string().into(),
        "--out".into(),
        output.into(),
    ])
}

#[tauri::command]
async fn render_external(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    scale: u32,
) -> Result<String, String> {
    if cfg!(feature = "distribution") {
        return Err("Unavailable in the distributed build".into());
    }
    use std::os::windows::process::CommandExt;
    // No path, shell fragments or executable names from IPC.
    let pick = |title: &str, extensions: &[&str]| {
        app.dialog()
            .file()
            .set_title(title)
            .add_filter(title, extensions)
            .blocking_pick_file()
            .ok_or("Cancelled")?
            .into_path()
            .map_err(message)
    };
    let tool = pick("Select an authorized, trusted dlss5-convert.exe", &["exe"])?;
    if !tool.is_absolute()
        || tool.to_string_lossy().starts_with(r"\\")
        || tool
            .file_name()
            .is_none_or(|v| !v.eq_ignore_ascii_case("dlss5-convert.exe"))
        || !tool.with_file_name("DLSSVideoPlayer.exe").is_file()
        || !tool
            .with_file_name("neural-runtime")
            .join("NeuralWorker.exe")
            .is_file()
    {
        return Err(
            "Use a complete authorized local converter installation with its neural worker.".into(),
        );
    }
    let input = pick(
        "Choose a local source video",
        &["mkv", "mp4", "mov", "webm", "avi"],
    )?;
    let output = app
        .dialog()
        .file()
        .set_title("New experimental output")
        .add_filter("Matroska", &["mkv"])
        .set_file_name("OpenPlayer-NR.mkv")
        .blocking_save_file()
        .ok_or("Cancelled")?
        .into_path()
        .map_err(message)?;
    let args = render_arguments(&input, &output, scale)?;
    let prompt = format!(
        "Run {} on this video? Only continue if you trust this installation and are licensed to use it. The tool runs with your account permissions and may use substantial GPU memory.",
        tool.display()
    );
    let approved = app
        .dialog()
        .message(prompt)
        .title("External full neural render")
        .buttons(tauri_plugin_dialog::MessageDialogButtons::OkCancel)
        .blocking_show();
    if !approved {
        return Err("Cancelled".into());
    }
    {
        let mut r = state.lock()?;
        if !r.snapshot.exclusive
            || r.snapshot.exporting
            || !is_isolated(r.configuration.applied)
            || (r.snapshot.playback.has_video && !r.snapshot.playback.paused)
        {
            return Err("Pause playback and enable exclusive processing first.".into());
        }
        r.snapshot.exporting = true;
    }
    let result = tauri::async_runtime::spawn_blocking(move || {
        let status = std::process::Command::new(&tool)
            .current_dir(tool.parent().ok_or("Missing converter directory")?)
            .args(args)
            .creation_flags(0x08000000)
            .status()
            .map_err(message)?;
        if !status.success() || output.metadata().map_or(true, |m| !m.is_file() || m.len() == 0) {
            return Err(format!(
                "External conversion failed ({status}). Check the local runtime and GPU requirements."
            ));
        }
        Ok("Converter finished. Open the MKV in exclusive mode. Check the converter logs for neural evaluation.".into())
    }).await;
    state.lock()?.snapshot.exporting = false;
    result.map_err(message)?
}

pub(crate) fn library_location() -> std::io::Result<PathBuf> {
    // Developer overrides must not displace the packaged runtime on a shared PC.
    if cfg!(feature = "distribution") {
        return Ok(std::env::current_exe()?.with_file_name("libmpv-2.dll"));
    }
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

#[tauri::command]
fn set_gpu_preference(key: String, state: tauri::State<'_, AppState>) -> Result<(), String> {
    let mut r = state.lock()?;
    if !matches!(key.as_str(), "auto" | "performance" | "efficient") {
        r.hardware.resolve_gpu(&key, None)?;
    }
    let path = &state.gpu_path;
    std::fs::create_dir_all(path.parent().ok_or("No preferences folder")?)
        .and_then(|_| std::fs::write(path, &key))
        .map_err(|_| "Could not save GPU preference")?;
    r.snapshot.gpu_preference = key;
    r.snapshot.gpu_message =
        Some("Saved for next launch. Playback continues on the current device.".into());
    Ok(())
}

#[tauri::command]
fn restart_gpu(
    key: String,
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
) -> Result<(), String> {
    if state.lock()?.snapshot.exporting {
        return Err("Wait for export to finish.".into());
    }
    set_gpu_preference(key, state)?;
    app.restart()
}
pub fn run() {
    tauri::Builder::default()
        .manage(extensions::Hub::default())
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
            let fallback = library_location()?;
            let mut library = crate::components::startup().unwrap_or_else(|| fallback.clone());
            let gpu_path = app.path().app_config_dir()?.join("gpu-preference.txt");
            let gpu_preference = std::fs::read_to_string(&gpu_path)
                .ok()
                .filter(|k| k.len() <= 512)
                .unwrap_or_else(|| "auto".into());
            let mut gpu_message = None;
            let mut gpu_requested = None;
            if gpu_preference != "auto" {
                if std::env::var_os("OPENPLAYER_SAFE_MODE").is_some() {
                    gpu_message = Some("Safe mode uses automatic GPU selection.".into());
                } else {
                    match scanner::scan(None)
                        .resolve_gpu(&gpu_preference, scanner::preferred_gpu(&gpu_preference))
                    {
                        Ok(name) => gpu_requested = name.map(str::to_owned),
                        Err(reason) => gpu_message = Some(reason.into()),
                    }
                }
            }
            let (mut player, mut engine_error) = if library.is_absolute() {
                match Player::on_gpu(&library, parent, gpu_requested.as_deref()).or_else(|err| {
                    if gpu_requested.is_none() {
                        return Err(err);
                    }
                    gpu_message =
                        Some("mpv rejected adapter selection. Retried with Automatic.".into());
                    Player::new(&library, parent)
                }) {
                    Ok(player) => (Some(player), None),
                    Err(error) => (None, Some(error.to_string())),
                }
            } else {
                (
                    None,
                    Some("OPENPLAYER_MPV_DLL must contain an absolute DLL path".into()),
                )
            };
            if player.is_none()
                && library != fallback
                && fallback.is_absolute()
                && let Ok(original) = Player::new(&fallback, parent)
            {
                library = fallback;
                player = Some(original);
                engine_error = None;
                gpu_message =
                    Some("Optional runtime failed. Using the previous installation.".into());
            }
            let discovery = discovery::Discovery::start(window.hwnd()?)?;
            let mut runtime = Runtime {
                watch: None,
                watch_id: 0,
                player,
                snapshot: Snapshot {
                    watch: None,
                    analysis: None,
                    exclusive: false,
                    exporting: false,
                    gpu_preference,
                    gpu_message,
                    gpu_requested,
                    renderer_index: None,
                    renderer_evidence: "Unconfirmed",
                    playback: Playback::default(),
                    enhancement: Report::default(),
                    hardware: None,
                    display: None,
                    connected_displays: None,
                    revision: 0,
                    plan: Plan::default(),
                    apply_ms: None,
                    active_index: None,
                    scan: discovery::Metrics::default(),
                    profile: Profile::Compatibility,
                    requested_decoder: Decoder::Auto,
                    fullscreen: false,
                    maximized: false,
                    pinned: false,
                    hdr_output: None,
                    engine_error,
                    profile_error: None,
                },
                configuration: Configuration::default(),
                guard: Guard::default(),
                previous: None,
                effects_ticket: 0,
                trace: if cfg!(feature = "distribution") {
                    None
                } else {
                    crate::benchmark::Trace::start()
                },
                hardware: Hardware::default(),
                displays: vec![],
                target: Target::default(),
                offscreen_since: None,
                global: Decoder::Auto,
                tuning: Tuning::default(),
            };
            runtime.apply_profile();
            app.manage(AppState {
                library,
                gpu_path,
                discovery,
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
                if matches!(event, WindowEvent::Destroyed) {
                    extensions::shutdown(&host);
                    capture::shutdown();
                    media_tools::cancel_analysis();
                }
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
                    extensions::shutdown(&owner);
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
            crate::components::components,
            capture::find_opening,
            capture::export_media,
            capture::export_status,
            capture::cancel_export,
            media_tools::studio,
            media_tools::analyze_media,
            media_tools::cancel_analysis,
            media_tools::save_captions,
            extensions::extension_hub,
            extensions::extension_import,
            extensions::extension_run,
            watch::watch_receive,
            watch::watch_messages,
            watch::watch_start,
            watch::watch_action,
            watch::watch_leave,
            watch::watch_qr,
            calibrate,
            exclusive,
            render_external,
            snapshot,
            set_effects,
            compare_frame,
            retry_profile,
            rescan_hardware,
            set_gpu_preference,
            restart_gpu,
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
    fn external_excludes_all_effects_and_uses_only_nr() {
        let original = Presentation::SAFE;
        let mut changed = original;
        changed.effects.deband = 20;
        assert!(is_isolated(Some(original)));
        assert!(!is_isolated(Some(changed)) && !is_isolated(None));
        let input = std::env::current_exe().unwrap();
        let output = input.with_extension("test.mkv");
        let args = render_arguments(&input, &output, 75).unwrap();
        assert_eq!(args[1], "--stages");
        assert_eq!(args[2], "nr");
        assert_eq!(args[6], "75");
        assert!(render_arguments(&input, &output, 12).is_err());
        assert!(render_arguments(&input, &input, 100).is_err());
    }
    #[test]
    fn override_tracks_identity_and_restores_global() {
        let mut tuning = Tuning::default();
        let mut display = Display {
            name: "Identical".into(),
            key: Some("a".repeat(64)),
            ..Default::default()
        };
        tuning.overrides.insert(
            "a".repeat(64),
            Override {
                decoder: Decoder::Sw,
                output: Output::Sdr,
                tone: Default::default(),
                peak: 0,
            },
        );
        assert_eq!(
            tuning.resolve(Decoder::Auto, Some(&display)).decoder,
            Decoder::Sw
        );
        display.key = Some("b".repeat(64));
        assert_eq!(
            tuning.resolve(Decoder::Auto, Some(&display)).decoder,
            Decoder::Auto
        );
        display.key = None;
        assert_eq!(
            tuning.resolve(Decoder::D3d11va, Some(&display)).decoder,
            Decoder::D3d11va
        );
        tuning.overrides.clear();
        display.key = Some("a".repeat(64));
        assert_eq!(
            tuning.resolve(Decoder::Auto, Some(&display)).output,
            Output::Auto
        );
    }
}
