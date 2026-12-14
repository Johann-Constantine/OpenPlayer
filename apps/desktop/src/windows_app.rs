use openplayer_hardware::{Display, DisplayConnection, Hardware, Profile, windows as scanner};
use openplayer_playback::{Playback, Player, Presentation};
use serde::Serialize;
use std::{
    path::{Path, PathBuf},
    sync::{
        Mutex, MutexGuard,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};
use tauri::{
    Manager, PhysicalPosition, PhysicalSize, Rect, Theme, Webview, WebviewUrl, Window, WindowEvent,
    webview::WebviewBuilder, window::WindowBuilder,
};
use windows::{
    Win32::{
        Foundation::HWND,
        UI::WindowsAndMessaging::{
            CreateWindowExW, HWND_TOP, SW_HIDE, SWP_NOACTIVATE, SWP_NOZORDER, SWP_SHOWWINDOW,
            SetWindowPos, ShowWindow, WINDOW_EX_STYLE, WS_CHILD, WS_CLIPCHILDREN, WS_CLIPSIBLINGS,
        },
    },
    core::w,
};

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct Snapshot {
    playback: Playback,
    hardware: Hardware,
    display: Option<Display>,
    connected_displays: Vec<DisplayConnection>,
    profile: Profile,
    automatic: bool,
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

#[derive(Clone, Copy)]
struct Surface {
    parent: isize,
    video: isize,
}

struct AppState {
    surface: Surface,
    runtime: Mutex<Runtime>,
    video_visible: AtomicBool,
    advanced: AtomicBool,
}

impl AppState {
    fn lock(&self) -> Result<MutexGuard<'_, Runtime>, String> {
        self.runtime
            .lock()
            .map_err(|_| "Playback state is unavailable".into())
    }

    fn layout(&self, webview: &Webview) {
        // Window events must keep pumping even when libmpv waits on its video thread.
        let video = self.video_visible.load(Ordering::Relaxed);
        let advanced = self.advanced.load(Ordering::Relaxed);
        if let Err(error) = self
            .surface
            .layout(&webview.window(), webview, video, advanced)
        {
            eprintln!("Could not lay out the playback surface: {error}");
        }
    }
}

impl Surface {
    fn create(window: &Window) -> Result<Self, Box<dyn std::error::Error>> {
        let parent = window.hwnd()?;
        let size = window.inner_size()?;
        // The STATIC HWND owns mpv's child window. The sibling WebView2 controller
        // occupies the controls region, which keeps WebView composition off the video path.
        let video = unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE(0),
                w!("STATIC"),
                w!(""),
                WS_CHILD | WS_CLIPCHILDREN | WS_CLIPSIBLINGS,
                0,
                0,
                size.width as i32,
                size.height as i32,
                Some(parent),
                None,
                None,
                None,
            )
        }?;
        Ok(Self {
            parent: parent.0 as isize,
            video: video.0 as isize,
        })
    }

    // Call on the owning window's UI thread.
    fn layout(
        self,
        window: &Window,
        webview: &Webview,
        video: bool,
        advanced: bool,
    ) -> Result<(), String> {
        let size = window.inner_size().map_err(message)?;
        if size.width == 0 || size.height == 0 {
            return Ok(());
        }
        let dpi = window.scale_factor().map_err(message)?;
        let panel_height = if advanced { 330.0 } else { 126.0 };
        let video_height = if video {
            size.height
                .saturating_sub(((panel_height * dpi).round() as u32).min(size.height * 2 / 3))
        } else {
            0
        };
        webview
            .set_bounds(Rect {
                position: PhysicalPosition::new(0, video_height as i32).into(),
                size: PhysicalSize::new(size.width, size.height - video_height).into(),
            })
            .map_err(message)?;

        let hwnd = HWND(self.video as *mut _);
        if video {
            unsafe {
                SetWindowPos(
                    hwnd,
                    Some(HWND_TOP),
                    0,
                    0,
                    size.width as i32,
                    video_height as i32,
                    SWP_NOACTIVATE | SWP_SHOWWINDOW,
                )
            }
            .map_err(message)?;
        } else {
            let _ = unsafe { ShowWindow(hwnd, SW_HIDE) };
            // Retain a nonzero target size while mpv initializes the next video.
            unsafe {
                SetWindowPos(
                    hwnd,
                    None,
                    0,
                    0,
                    size.width as i32,
                    size.height as i32,
                    SWP_NOACTIVATE | SWP_NOZORDER,
                )
            }
            .map_err(message)?;
        }
        Ok(())
    }
}

impl Runtime {
    fn apply_profile(&mut self) {
        let hardware = self
            .snapshot
            .hardware
            .graphics
            .iter()
            .any(|adapter| !adapter.software);
        let display = self.snapshot.display.as_ref();
        let profile = Profile::select(display, hardware, self.snapshot.automatic);
        let hdr_output =
            profile.hardware_decode() && display.is_some_and(|display| display.hdr_active);
        let settings = Presentation {
            hardware_decode: profile.hardware_decode(),
            scaler: profile.scaler(),
            hdr_output,
            peak_nits: display.and_then(|display| display.peak_nits),
        };
        if self.configuration == Some(settings) {
            self.snapshot.profile = profile;
            return;
        }
        let outcome = self
            .player
            .as_mut()
            .map(|player| player.configure(settings));
        match outcome {
            Some(Err(error)) => self.snapshot.profile_error = Some(error.to_string()),
            Some(Ok(())) | None => {
                self.snapshot.profile_error = None;
                self.snapshot.profile = profile;
                self.snapshot.hdr_output = self.player.is_some() && hdr_output;
                self.configuration = Some(settings);
            }
        }
    }
}

fn message(error: impl std::fmt::Display) -> String {
    error.to_string()
}

#[tauri::command]
async fn snapshot(
    app: tauri::AppHandle,
    webview: Webview,
    state: tauri::State<'_, AppState>,
) -> Result<Snapshot, String> {
    let snapshot = {
        let mut runtime = state.lock()?;
        let now = Instant::now();
        if now >= runtime.next_scan {
            runtime.next_scan = now + Duration::from_millis(1000);
            let displays = scanner::scan_displays(state.surface.parent);
            runtime.snapshot.display = displays.active;
            runtime.snapshot.connected_displays = displays.connected;
            runtime.apply_profile();
        }
        if let Some(player) = runtime.player.as_mut() {
            runtime.snapshot.playback = player.snapshot();
        }
        runtime.snapshot.clone()
    };
    let video = snapshot.playback.has_video;
    if state.video_visible.swap(video, Ordering::Relaxed) != video {
        schedule_layout(&app, webview)?;
    }
    Ok(snapshot)
}

fn schedule_layout(app: &tauri::AppHandle, webview: Webview) -> Result<(), String> {
    let handle = app.clone();
    app.run_on_main_thread(move || handle.state::<AppState>().layout(&webview))
        .map_err(message)
}

fn with_player(
    state: &AppState,
    action: impl FnOnce(&mut Player) -> Result<(), openplayer_playback::Error>,
) -> Result<(), String> {
    let mut runtime = state.lock()?;
    let error = runtime.snapshot.engine_error.clone();
    let player = runtime
        .player
        .as_mut()
        .ok_or_else(|| error.unwrap_or_else(|| "Playback engine unavailable".into()))?;
    action(player).map_err(message)
}

#[tauri::command]
async fn open_media(path: PathBuf, state: tauri::State<'_, AppState>) -> Result<(), String> {
    with_player(&state, |player| player.open(&path))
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
async fn set_automatic(automatic: bool, state: tauri::State<'_, AppState>) -> Result<(), String> {
    let mut runtime = state.lock()?;
    runtime.snapshot.automatic = automatic;
    runtime.apply_profile();
    Ok(())
}

#[tauri::command]
async fn set_advanced(
    open: bool,
    app: tauri::AppHandle,
    webview: Webview,
    state: tauri::State<'_, AppState>,
) -> Result<(), String> {
    state.advanced.store(open, Ordering::Relaxed);
    schedule_layout(&app, webview)
}

#[tauri::command]
async fn toggle_fullscreen(window: Window) -> Result<(), String> {
    let fullscreen = window.is_fullscreen().map_err(message)?;
    window.set_fullscreen(!fullscreen).map_err(message)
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
                .theme(Some(Theme::Dark))
                .inner_size(1140.0, 780.0)
                .min_inner_size(640.0, 480.0)
                .visible(false)
                .build()?;
            let surface = Surface::create(&window)?;
            let library = library_location()?;
            let (player, engine_error) = if library.is_absolute() {
                match Player::new(Path::new(&library), surface.video) {
                    Ok(player) => (Some(player), None),
                    Err(error) => (None, Some(error.to_string())),
                }
            } else {
                (
                    None,
                    Some("OPENPLAYER_MPV_DLL must contain an absolute DLL path".into()),
                )
            };
            let displays = scanner::scan_displays(surface.parent);
            let mut runtime = Runtime {
                player,
                snapshot: Snapshot {
                    playback: Playback::default(),
                    hardware: scanner::scan(),
                    display: displays.active,
                    connected_displays: displays.connected,
                    profile: Profile::Compatibility,
                    automatic: true,
                    hdr_output: false,
                    engine_error,
                    profile_error: None,
                },
                configuration: None,
                next_scan: Instant::now(),
            };
            runtime.apply_profile();
            app.manage(AppState {
                surface,
                runtime: Mutex::new(runtime),
                video_visible: AtomicBool::new(false),
                advanced: AtomicBool::new(false),
            });
            let webview = window.add_child(
                WebviewBuilder::new("main", WebviewUrl::App("index.html".into())),
                PhysicalPosition::new(0, 0),
                window.inner_size()?,
            )?;
            let handle = app.handle().clone();
            window.on_window_event(move |event| {
                if matches!(
                    event,
                    WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. }
                ) {
                    handle.state::<AppState>().layout(&webview);
                }
            });
            window.show()?;
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            snapshot,
            open_media,
            toggle_pause,
            stop,
            seek,
            set_volume,
            toggle_mute,
            set_automatic,
            set_advanced,
            toggle_fullscreen,
        ])
        .run(tauri::generate_context!())
        .expect("OpenPlayer could not start");
}
