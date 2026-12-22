//! libmpv client and playback state. Platform-specific surfaces provide a native handle.

pub mod analysis;
pub mod calibration;
mod capture;
mod compare;
pub mod compatibility;
mod controls;
mod diagnostics;
pub mod dialogue;
mod display_motion;
pub mod effects;
pub mod enhancement;
pub mod motion;
mod passes;
mod planner;
mod presentation;
mod providers;
mod smart;
pub mod studio;
pub use compare::Comparison;
pub use controls::{Aspect, Control, Decoder, Deinterlace, Details, Options};
pub use diagnostics::Diagnostics;
pub use presentation::{Configuration, Presentation, Tone};
pub use providers::Filter;

use libloading::Library;
use serde::Serialize;
use std::{
    ffi::{CStr, CString, c_char, c_int, c_void},
    path::Path,
    ptr::{self, NonNull},
};

#[repr(C)]
struct Event {
    id: c_int,
    error: c_int,
    reply_userdata: u64,
    data: *const c_void,
}

#[repr(C)]
struct EndFile {
    reason: c_int,
    error: c_int,
    playlist_id: i64,
}

// Prefix of mpv_event_log_message in client.h, borrowed until the next event.
#[repr(C)]
struct LogMessage {
    prefix: *const c_char,
    level: *const c_char,
    text: *const c_char,
}

struct Api {
    request_logs: unsafe extern "C" fn(*mut c_void, *const c_char) -> c_int,
    create: unsafe extern "C" fn() -> *mut c_void,
    initialize: unsafe extern "C" fn(*mut c_void) -> c_int,
    terminate: unsafe extern "C" fn(*mut c_void),
    set_option: unsafe extern "C" fn(*mut c_void, *const c_char, *const c_char) -> c_int,
    set_property: unsafe extern "C" fn(*mut c_void, *const c_char, *const c_char) -> c_int,
    get_property: unsafe extern "C" fn(*mut c_void, *const c_char, c_int, *mut c_void) -> c_int,
    get_string: unsafe extern "C" fn(*mut c_void, *const c_char) -> *mut c_char,
    free_node: unsafe extern "C" fn(*mut passes::Node),
    free: unsafe extern "C" fn(*mut c_void),
    command_async: unsafe extern "C" fn(*mut c_void, u64, *const *const c_char) -> c_int,
    abort: unsafe extern "C" fn(*mut c_void, u64),
    command: unsafe extern "C" fn(*mut c_void, *const *const c_char) -> c_int,
    wait_event: unsafe extern "C" fn(*mut c_void, f64) -> *const Event,
    error_string: unsafe extern "C" fn(c_int) -> *const c_char,
    _library: Library,
}

impl Api {
    fn load(path: &Path) -> Result<Self, Error> {
        let path = path.canonicalize().map_err(|source| Error::LibraryPath {
            path: path.display().to_string(),
            source,
        })?;
        // The application trusts the local libmpv selected by the user or distributed
        // alongside the executable. On Windows, resolve its dependencies from that
        // directory and trusted loader locations, independent of the working directory.
        #[cfg(windows)]
        let library: Library = unsafe {
            use libloading::os::windows::{
                LOAD_LIBRARY_SEARCH_DEFAULT_DIRS, LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR, Library,
            };
            Library::load_with_flags(
                path,
                LOAD_LIBRARY_SEARCH_DEFAULT_DIRS | LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR,
            )?
            .into()
        };
        #[cfg(not(windows))]
        let library = unsafe { Library::new(path)? };

        // These symbols are the published libmpv client ABI and live as long as the library.
        unsafe {
            let version = library
                .get::<unsafe extern "C" fn() -> std::ffi::c_ulong>(b"mpv_client_api_version")?;
            if version() >> 16 != 2 {
                return Err(Error::ApiVersion);
            }
            Ok(Self {
                request_logs: *library.get(b"mpv_request_log_messages")?,
                create: *library.get(b"mpv_create")?,
                initialize: *library.get(b"mpv_initialize")?,
                terminate: *library.get(b"mpv_terminate_destroy")?,
                set_option: *library.get(b"mpv_set_option_string")?,
                set_property: *library.get(b"mpv_set_property_string")?,
                get_property: *library.get(b"mpv_get_property")?,
                get_string: *library.get(b"mpv_get_property_string")?,
                free_node: *library.get(b"mpv_free_node_contents")?,
                free: *library.get(b"mpv_free")?,
                command_async: *library.get(b"mpv_command_async")?,
                abort: *library.get(b"mpv_abort_async_command")?,
                command: *library.get(b"mpv_command")?,
                wait_event: *library.get(b"mpv_wait_event")?,
                error_string: *library.get(b"mpv_error_string")?,
                _library: library,
            })
        }
    }

    fn describe(&self, status: c_int) -> String {
        // libmpv returns a process-owned error string for every status.
        unsafe { CStr::from_ptr((self.error_string)(status)) }
            .to_string_lossy()
            .into_owned()
    }

    fn check(&self, status: c_int, action: &str) -> Result<(), Error> {
        if status < 0 {
            return Err(Error::Mpv {
                action: action.into(),
                message: self.describe(status),
            });
        }
        Ok(())
    }
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("Could not find libmpv at {path}: {source}")]
    LibraryPath {
        path: String,
        source: std::io::Error,
    },
    #[error("Could not load libmpv: {0}")]
    Library(#[from] libloading::Error),
    #[error("OpenPlayer requires a libmpv 2.x client API")]
    ApiVersion,
    #[error("Could not create a libmpv player")]
    Create,
    #[error("Could not {action}: {message}")]
    Mpv { action: String, message: String },
    #[error("Could not open the selected media file: {0}")]
    MediaPath(#[from] std::io::Error),
    #[error("Select a local media file with a valid Unicode filename")]
    InvalidPath,
    #[error("Select a local media file before using playback controls")]
    NoFile,
    #[error("No subtitle track available")]
    NoSubtitle,
    #[error("Enter a direct HTTP or HTTPS media URL without credentials")]
    InvalidUrl,
    #[error("Unsupported playback option or value outside the allowed range")]
    InvalidValue,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Status {
    #[default]
    Idle,
    Loading,
    Ready,
    Ended,
    Error,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Playback {
    pub status: Status,
    pub generation: u64,
    pub warnings: Vec<String>,
    pub details: Details,
    pub version: Option<String>,
    pub file_name: Option<String>,
    pub position: f64,
    pub duration: Option<f64>,
    pub paused: bool,
    pub volume: f64,
    pub muted: bool,
    pub seek_pending: bool,
    pub has_video: bool,
    pub decoder: Option<String>,
    pub decoder_known: bool,
    pub error: Option<String>,
}

impl Default for Playback {
    fn default() -> Self {
        Self {
            status: Status::Idle,
            generation: 0,
            warnings: vec![],
            details: Details::default(),
            version: None,
            file_name: None,
            position: 0.0,
            duration: None,
            paused: true,
            volume: 75.0,
            muted: false,
            seek_pending: false,
            has_video: false,
            decoder: None,
            decoder_known: false,
            error: None,
        }
    }
}

pub struct Player {
    api: Api,
    handle: NonNull<c_void>,
    state: Playback,
    local_file: Option<std::path::PathBuf>,
    sampler: analysis::Sampler,
    requested_id: Option<i64>,
    active_id: Option<i64>,
    previous_subtitle: Option<i64>,
    metadata_dirty: bool,
    device_lost: bool,
    managed: effects::Managed,
    filters: providers::Session,
    counts: (i64, i64),
    volume_cap: f64,
    audio_events: diagnostics::AudioEvents,
    audio_mix: studio::Mix,
    caption_look: Option<studio::Look>,
    applied: Option<Options>,
}

// The libmpv client handle can move between threads. &mut self serializes the event
// consumer, and the desktop keeps the player under a mutex.
unsafe impl Send for Player {}

impl Player {
    pub fn new(path: &Path, parent_window: isize) -> Result<Self, Error> {
        Self::on_gpu(path, parent_window, None)
    }

    pub fn on_gpu(path: &Path, parent_window: isize, adapter: Option<&str>) -> Result<Self, Error> {
        let wid = (parent_window as usize).to_string();
        let mut options = vec![
            (c"wid", wid.as_str()),
            (c"vo", "gpu-next"),
            (c"gpu-api", "d3d11"),
            (c"gpu-context", "d3d11"),
            (c"hwdec", "auto-safe"),
        ];
        if let Some(name) = adapter {
            options.push((c"d3d11-adapter", name));
        }
        let player = Self::initialize(path, &options)?;
        if adapter.is_some() && player.string(c"d3d11-adapter").as_deref() != adapter {
            return Err(Error::InvalidValue);
        }
        Ok(player)
    }

    fn initialize(path: &Path, video_options: &[(&CStr, &str)]) -> Result<Self, Error> {
        let api = Api::load(path)?;
        let handle = NonNull::new(unsafe { (api.create)() }).ok_or(Error::Create)?;
        let mut player = Self {
            api,
            handle,
            state: Playback::default(),
            local_file: None,
            sampler: Default::default(),
            requested_id: None,
            active_id: None,
            previous_subtitle: None,
            metadata_dirty: true,
            device_lost: false,
            managed: Default::default(),
            filters: Default::default(),
            counts: (0, 0),
            volume_cap: 100.,
            audio_events: Default::default(),
            audio_mix: Default::default(),
            caption_look: None,
            applied: None,
        };
        for &(name, value) in [
            (c"config", "no"),
            (c"load-scripts", "no"),
            (c"ytdl", "no"),
            (c"load-unsafe-playlists", "no"),
            (c"access-references", "no"),
            (c"autoload-files", "no"),
            (c"demuxer-lavf-o", "protocol_whitelist=file"),
            (c"idle", "yes"),
            (c"keep-open", "yes"),
            (c"input-default-bindings", "no"),
            (c"input-vo-keyboard", "no"),
            (c"input-cursor", "no"),
            (c"osc", "no"),
            (c"volume", "75"),
            (c"replaygain", "no"),
            (c"replaygain-fallback", "0"),
            (c"ad-lavc-ac3drc", "0"),
            (c"audio-exclusive", "no"),
            (c"volume-max", "100"),
            (c"screenshot-format", "png"),
            (c"osd-level", "0"),
            (c"tls-verify", "yes"),
            (
                c"reset-on-next-file",
                "aid,sid,secondary-sid,sub-visibility,secondary-sub-visibility,secondary-sub-delay,sub-delay,sub-speed,audio-delay",
            ),
            (c"audio-pitch-correction", "yes"),
            (c"target-colorspace-hint", "no"),
            (c"target-trc", "srgb"),
            (c"target-prim", "bt.709"),
            (c"target-peak", "100"),
            (c"tone-mapping", "auto"),
        ]
        .iter()
        .chain(video_options)
        {
            let value = CString::new(value).map_err(|_| Error::InvalidValue)?;
            player.api.check(
                unsafe {
                    (player.api.set_option)(player.handle.as_ptr(), name.as_ptr(), value.as_ptr())
                },
                &format!("set {}", name.to_string_lossy()),
            )?;
        }
        player.api.check(
            unsafe { (player.api.initialize)(player.handle.as_ptr()) },
            "initialize libmpv",
        )?;
        player.api.check(
            unsafe { (player.api.request_logs)(player.handle.as_ptr(), c"warn".as_ptr()) },
            "subscribe to libmpv warnings",
        )?;
        player.state.version = player.string(c"mpv-version");
        player.discover_filters();
        Ok(player)
    }

    pub fn open(&mut self, path: &Path) -> Result<(), Error> {
        if !is_local_path(path) || !path.is_file() {
            return Err(Error::InvalidPath);
        }
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .ok_or(Error::InvalidPath)?;
        let path = path.canonicalize()?;
        if !is_local_path(&path) {
            return Err(Error::InvalidPath);
        }
        let path = path.to_str().ok_or(Error::InvalidPath)?;
        self.load(path, name)?;
        self.local_file = Some(path.into());
        Ok(())
    }

    pub fn open_stream(&mut self, input: &str) -> Result<(), Error> {
        let url = url::Url::parse(input).map_err(|_| Error::InvalidUrl)?;
        if !matches!(url.scheme(), "http" | "https")
            || !url.has_host()
            || !url.username().is_empty()
            || url.password().is_some()
            || input.len() > 8192
        {
            return Err(Error::InvalidUrl);
        }
        self.load(url.as_str(), url.host_str().unwrap_or("Stream"))
    }

    fn load(&mut self, path: &str, name: &str) -> Result<(), Error> {
        self.cancel_analysis();
        self.receive_events();
        self.clear_loop()?;
        self.apply_filter(Filter::default())?;
        self.apply_display_motion(None)?;
        self.trace_video();
        if self.apply_effects(effects::Effects::ORIGINAL).is_err() {
            self.managed.failed = true;
            self.state.warnings.push(
                "Unable to reset optional processing. Retrying with the display profile.".into(),
            );
        }
        // mpv opens direct HTTP(S) inputs itself. Keep nested demuxer references
        // restricted even when the explicitly requested input is a stream.
        self.command(&["loadfile", path, "replace"])?;
        self.local_file = None;
        self.state.generation = self.state.generation.wrapping_add(1);
        self.state.details = Details::default();
        self.previous_subtitle = None;
        self.metadata_dirty = true;
        self.device_lost = false;
        self.requested_id = self.property::<i64>(c"playlist/0/id", 4);
        self.active_id = None;
        self.state.status = Status::Loading;
        self.state.seek_pending = false;
        self.state.file_name = Some(name.to_owned());
        self.state.position = 0.0;
        self.state.duration = None;
        self.state.has_video = false;
        self.state.decoder = None;
        self.state.decoder_known = false;
        self.state.error = None;
        self.set(c"pause", "no")
    }

    pub fn stop(&mut self) -> Result<(), Error> {
        self.clear_loop()?;
        self.cancel_analysis();
        self.command(&["stop"])?;
        self.previous_subtitle = None;
        self.local_file = None;
        self.apply_filter(Filter::default())?;
        self.apply_display_motion(None)?;
        self.requested_id = None;
        self.active_id = None;
        self.state = Playback {
            version: self.state.version.clone(),
            generation: self.state.generation,
            volume: self.state.volume,
            muted: self.state.muted,
            ..Playback::default()
        };
        Ok(())
    }

    pub fn local_file(&self) -> Option<&Path> {
        self.local_file.as_deref()
    }
    pub fn set_paused(&mut self, paused: bool) -> Result<(), Error> {
        self.require_loaded()?;
        self.set(c"pause", if paused { "yes" } else { "no" })
    }
    pub fn monitor(&mut self) -> &Playback {
        self.refresh_playback();
        &self.state
    }
    pub fn toggle_pause(&mut self) -> Result<(), Error> {
        self.require_loaded()?;
        if self.flag(c"eof-reached").unwrap_or(false) {
            self.seek(0.0)?;
            return self.set(c"pause", "no");
        }
        self.command(&["cycle", "pause"])
    }

    pub fn seek(&mut self, seconds: f64) -> Result<(), Error> {
        self.require_loaded()?;
        if !seconds.is_finite() {
            return Err(Error::InvalidValue);
        }
        let target = seconds.clamp(
            0.0,
            self.number(c"duration")
                .filter(|duration| *duration > 0.0)
                .unwrap_or(f64::MAX),
        );
        self.command(&["seek", &target.to_string(), "absolute", "exact"])?;
        self.state.seek_pending = true;
        Ok(())
    }

    pub fn volume(&mut self, volume: f64) -> Result<(), Error> {
        self.volume_from(volume, "user")
    }
    pub fn restore_volume(&mut self, volume: f64) -> Result<(), Error> {
        self.volume_from(volume, "startup")
    }
    fn volume_from(&mut self, volume: f64, source: &'static str) -> Result<(), Error> {
        if !volume.is_finite() {
            return Err(Error::InvalidValue);
        }
        self.set(c"volume", &volume.clamp(0.0, self.volume_cap).to_string())?;
        self.audio_events.writes += 1;
        self.audio_events.origin = source;
        Ok(())
    }
    pub fn set_mute(&mut self, muted: bool) -> Result<(), Error> {
        self.set(c"mute", if muted { "yes" } else { "no" })
    }

    pub fn toggle_mute(&mut self) -> Result<(), Error> {
        self.command(&["cycle", "mute"])
    }

    pub fn generation(&self) -> u64 {
        self.state.generation
    }

    fn refresh_playback(&mut self) {
        self.receive_events();
        self.refresh_speed();
        self.state.volume = self.number(c"volume").unwrap_or(self.state.volume);
        self.state.muted = self.flag(c"mute").unwrap_or(false);
        if matches!(self.state.status, Status::Ready | Status::Ended) {
            self.refresh_details();
            self.state.duration = self.number(c"duration").filter(|value| *value > 0.0);
            self.state.position = self.number(c"time-pos").unwrap_or(self.state.position);
            self.state.paused = self.flag(c"pause").unwrap_or(true);
            self.state.has_video = self.state.details.codec.is_some();
            let decoder = self
                .string(c"hwdec-current")
                .filter(|s| !s.is_empty() && self.state.has_video);
            self.state.decoder_known = decoder.is_some();
            self.state.decoder = decoder.filter(|s| s != "no");
            self.state.status = if self.flag(c"eof-reached").unwrap_or(false) {
                Status::Ended
            } else {
                Status::Ready
            };
        }
        // Deliver diagnostics only once and keep them out of preferences.
        if self.state.status != Status::Ready {
            self.state.seek_pending = false;
        }
    }
    pub fn snapshot(&mut self) -> Playback {
        self.refresh_playback();
        let snapshot = self.state.clone();
        self.state.warnings.clear();
        snapshot
    }

    fn require_loaded(&mut self) -> Result<(), Error> {
        self.receive_events();
        if matches!(self.state.status, Status::Ready | Status::Ended) {
            return Ok(());
        }
        Err(Error::NoFile)
    }

    fn receive_events(&mut self) {
        const LOG_MESSAGE: c_int = 2;
        const START_FILE: c_int = 6;
        const END_FILE: c_int = 7;
        const FILE_LOADED: c_int = 8;
        const END_ERROR: c_int = 4;
        const END_EOF: c_int = 0;

        loop {
            // Each event remains valid until the next call to mpv_wait_event.
            let event = unsafe { &*(self.api.wait_event)(self.handle.as_ptr(), 0.0) };
            match event.id {
                0 => break,
                5 => {
                    // SAFETY: MPV_EVENT_COMMAND_REPLY borrows an mpv_event_command whose first
                    // field is result. Finish sampling before the next mpv_wait_event.
                    let frame = if event.error >= 0 && !event.data.is_null() {
                        unsafe { &*event.data.cast::<passes::Node>() }.video_frame()
                    } else {
                        None
                    };
                    self.sampler.accept(event.reply_userdata, frame);
                }
                LOG_MESSAGE if !event.data.is_null() => {
                    // SAFETY: LOG_MESSAGE owns a valid mpv_event_log_message and
                    // NUL-terminated text until the next call to mpv_wait_event.
                    let message = unsafe { &*event.data.cast::<LogMessage>() };
                    if !message.text.is_null() {
                        let text = unsafe { CStr::from_ptr(message.text) }.to_string_lossy();
                        if !message.prefix.is_null() {
                            let prefix = unsafe { CStr::from_ptr(message.prefix) }.to_bytes();
                            if (prefix.starts_with(b"ao") || prefix == b"audio")
                                && text.to_ascii_lowercase().contains("underrun")
                            {
                                self.audio_events.underruns += 1;
                            }
                            self.filters.message(prefix, text.trim());
                            if text.contains("Falling back to software screenshot")
                                || text.contains("Failed creating target FBO for screenshot")
                            {
                                self.managed.capture_failed = true;
                            } else if prefix.starts_with(b"vo/")
                                && !self.managed.defaults.is_empty()
                            {
                                let line = text.to_ascii_lowercase();
                                if [
                                    "fail",
                                    "error",
                                    "out of memory",
                                    "cannot",
                                    "could not",
                                    "invalid",
                                    "unable",
                                ]
                                .iter()
                                .any(|s| line.contains(s))
                                {
                                    self.managed.failed = true;
                                }
                            }
                            if (prefix.starts_with(b"vo/") || prefix.starts_with(b"vd/"))
                                && [
                                    "DXGI_ERROR_DEVICE_REMOVED",
                                    "DXGI_ERROR_DEVICE_RESET",
                                    "DXGI_ERROR_DEVICE_HUNG",
                                ]
                                .iter()
                                .any(|code| text.contains(code))
                            {
                                self.device_lost = true;
                            }
                        }
                        if !message.level.is_null()
                            && !matches!(
                                unsafe { CStr::from_ptr(message.level) }.to_bytes(),
                                b"warn" | b"error" | b"fatal"
                            )
                        {
                            continue;
                        }
                        if self.state.warnings.len() < 20 && !text.contains(['/', '\\', '?']) {
                            self.state
                                .warnings
                                .push(text.trim().chars().take(320).collect());
                        }
                    }
                }
                17 => self.metadata_dirty = true, // MPV_EVENT_VIDEO_RECONFIG
                18 => self.audio_events.reconfigs += 1,
                21 => {
                    self.state.seek_pending = false;
                    self.filters.restarted = self.filters.restarted.wrapping_add(1)
                } // PLAYBACK_RESTART
                24 => {
                    self.state.seek_pending = false;
                    self.metadata_dirty = true;
                    if self.state.status == Status::Loading {
                        if self.flag(c"idle-active") == Some(true) {
                            self.state.status = Status::Error;
                            self.state.error =
                                Some("Playback interrupted. Reopen the file.".into());
                        } else if self.string(c"file-format").is_some() {
                            self.state.status = Status::Ready;
                        }
                    }
                }
                START_FILE if self.state.file_name.is_some() && !event.data.is_null() => {
                    self.active_id = Some(unsafe { *event.data.cast::<i64>() });
                }
                FILE_LOADED
                    if self.active_id.is_some()
                        && self
                            .requested_id
                            .is_none_or(|id| Some(id) == self.active_id) =>
                {
                    self.state.status = Status::Ready;
                }
                END_FILE if !event.data.is_null() && self.state.file_name.is_some() => {
                    let end = unsafe { &*event.data.cast::<EndFile>() };
                    if self.requested_id.or(self.active_id) == Some(end.playlist_id) {
                        match end.reason {
                            END_ERROR => {
                                self.device_lost |= end.error == -15; // MPV_ERROR_VO_INIT_FAILED
                                self.state.status = Status::Error;
                                self.state.has_video = false;
                                self.state.error = Some(self.api.describe(end.error));
                            }
                            END_EOF if self.state.status == Status::Ready => {
                                self.state.status = Status::Ended;
                                self.state.paused = true;
                            }
                            END_EOF | 5 if self.state.status == Status::Loading => {
                                self.state.status = Status::Error;
                                self.state.error =
                                    Some("The file contains no playable media".into());
                            }
                            _ => {}
                        }
                    }
                }
                _ => {}
            }
        }
        self.end_trace_if_due();
    }

    fn set(&self, name: &CStr, value: &str) -> Result<(), Error> {
        let value = CString::new(value).map_err(|_| Error::InvalidPath)?;
        self.api.check(
            unsafe { (self.api.set_property)(self.handle.as_ptr(), name.as_ptr(), value.as_ptr()) },
            &format!("set {}", name.to_string_lossy()),
        )
    }

    fn command(&self, words: &[&str]) -> Result<(), Error> {
        let arguments: Vec<_> = words
            .iter()
            .map(|word| CString::new(*word))
            .collect::<Result<_, _>>()
            .map_err(|_| Error::InvalidPath)?;
        let pointers: Vec<_> = arguments
            .iter()
            .map(|word| word.as_ptr())
            .chain([ptr::null()])
            .collect();
        self.api.check(
            unsafe { (self.api.command)(self.handle.as_ptr(), pointers.as_ptr()) },
            words[0],
        )
    }

    // Call sites pair the libmpv format with its corresponding C value type.
    fn property<T: Default>(&self, name: &CStr, format: c_int) -> Option<T> {
        let mut value = T::default();
        let status = unsafe {
            (self.api.get_property)(
                self.handle.as_ptr(),
                name.as_ptr(),
                format,
                (&mut value as *mut T).cast(),
            )
        };
        (status >= 0).then_some(value)
    }

    fn flag(&self, name: &CStr) -> Option<bool> {
        self.property::<c_int>(name, 3).map(|value| value != 0)
    }

    fn number(&self, name: &CStr) -> Option<f64> {
        self.property::<f64>(name, 5)
            .filter(|value| value.is_finite())
    }

    fn string(&self, name: &CStr) -> Option<String> {
        let value =
            NonNull::new(unsafe { (self.api.get_string)(self.handle.as_ptr(), name.as_ptr()) })?;
        let string = unsafe { CStr::from_ptr(value.as_ptr()) }
            .to_string_lossy()
            .into_owned();
        unsafe { (self.api.free)(value.as_ptr().cast()) };
        Some(string)
    }
}

fn is_local_path(path: &Path) -> bool {
    #[cfg(windows)]
    {
        use std::path::{Component, Prefix};

        // Match a drive path before making filesystem calls, excluding UNC and
        // device namespace paths. Recheck the canonical path for local symlinks.
        path.is_absolute()
            && matches!(
                path.components().next(),
                Some(Component::Prefix(prefix))
                    if matches!(prefix.kind(), Prefix::Disk(_) | Prefix::VerbatimDisk(_))
            )
    }
    #[cfg(not(windows))]
    {
        path.is_absolute()
    }
}

impl Drop for Player {
    fn drop(&mut self) {
        unsafe { (self.api.terminate)(self.handle.as_ptr()) };
    }
}

#[cfg(test)]
mod tests {
    #[cfg(target_os = "linux")]
    mod cases {
        include!("../tests/common/cases.rs");
    }
    use super::*;
    use std::{
        thread,
        time::{Duration, Instant},
    };

    #[test]
    #[ignore = "generated fixtures from scripts/check-media.py"]
    fn measure_output() {
        let Some(dir) = std::env::var_os("OPENPLAYER_FIXTURES") else {
            return;
        };
        let dir = Path::new(&dir);
        let dll = std::env::var_os("OPENPLAYER_MPV_DLL").unwrap();
        for item in std::fs::read_dir(dir).unwrap() {
            let path = item.unwrap().path();
            let name = path.file_name().unwrap().to_str().unwrap();
            if !name.starts_with("input-") {
                continue;
            }
            let out = dir.join(format!("render-{name}.wav"));
            let mut player = Player::initialize(
                Path::new(&dll),
                &[
                    (c"vo", "null"),
                    (c"ao", "pcm"),
                    (c"ao-pcm-file", out.to_str().unwrap()),
                    (c"audio-channels", "stereo"),
                    (c"ao-pcm-waveheader", "yes"),
                ],
            )
            .unwrap();
            let level = match name {
                "input-level50.wav" => 50.,
                "input-level80.wav" => 80.,
                "input-level125.wav" => 125.,
                _ => 75.,
            };
            if level > 100. {
                player
                    .apply_options(&Options {
                        decoder: Decoder::Auto,
                        aspect: Aspect::Fit,
                        deinterlace: Deinterlace::Auto,
                        volume_cap: 200,
                        audio_language: String::new(),
                        subtitle_language: String::new(),
                        font_size: 42,
                        color: "#ffffff".into(),
                        outline: 2,
                        offset: 0,
                        custom: String::new(),
                    })
                    .unwrap();
            }
            if level == 75. {
                player.restore_volume(level).unwrap();
            } else {
                player.volume(level).unwrap();
            }
            player.open(&path).unwrap();
            if name.contains("h264") {
                wait_for(&mut player, |s| {
                    s.status == Status::Ready && s.position > 0.2
                });
                player.toggle_pause().unwrap();
                wait_for(&mut player, |s| s.paused);
                let _ = player.analysis(true);
                player
                    .configure(Presentation {
                        scaler: "spline36",
                        ..Presentation::SAFE
                    })
                    .unwrap();
                player.toggle_pause().unwrap();
            }
            let end = wait_for(&mut player, |s| s.status == Status::Ended);
            assert_eq!(end.volume, level);
            assert_eq!(player.audio_events.writes, 1);
            assert!(!end.muted);
            if name.starts_with("input-video") {
                assert!(
                    end.details.codec.is_some() && end.details.fps.is_some(),
                    "{end:?}"
                );
                let d = player.diagnostics(true);
                eprintln!("{name} {:?} {:?}", d.info, d.audio);
                assert!(d.info.contains_key("file-format"));
                assert!(
                    d.info
                        .get("file-size")
                        .is_some_and(|v| v.parse::<u64>().unwrap() > 0)
                );
                assert!(player.diagnostics(false).info.is_empty());
                assert_eq!(player.number(c"volume"), Some(75.));
                assert_eq!(player.flag(c"mute"), Some(false));
                if name.contains("hevc") {
                    assert_eq!(end.details.transfer.as_deref(), Some("pq"));
                }
                if name.contains("h264") && std::env::var_os("OPENPLAYER_TEST_NEW_DLL").is_some() {
                    assert!(d.info.contains_key("current-tracks/video/demux-bitrate"));
                }

                if name.contains("multi") {
                    assert_eq!(end.details.tracks.len(), 3);
                }
            }
        }
    }

    fn wait_for(player: &mut Player, ready: impl Fn(&Playback) -> bool) -> Playback {
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            let state = player.snapshot();
            if ready(&state) {
                return state;
            }
            assert!(Instant::now() < deadline, "{state:?}");
            thread::sleep(Duration::from_millis(20));
        }
    }

    #[cfg(target_os = "linux")]
    #[test]
    #[ignore = "requires X11, OpenGL, libmpv, a 320x180 test clip and output directory"]
    fn gpu_comparison() {
        let dir = std::env::var_os("OPENPLAYER_TEST_EFFECTS").expect("Output directory");
        let mut player = Player::initialize(
            Path::new(&std::env::var_os("OPENPLAYER_MPV_DLL").unwrap()),
            &[
                (c"vo", "gpu-next"),
                (c"gpu-api", "opengl"),
                (c"gpu-sw", "yes"),
                (c"geometry", "640x360"),
                (c"ao", "null"),
            ],
        )
        .unwrap();
        player
            .open(Path::new(
                &std::env::var_os("OPENPLAYER_TEST_MEDIA").unwrap(),
            ))
            .unwrap();
        wait_for(&mut player, |s| s.has_video && s.position > 0.25);
        if std::env::var_os("OPENPLAYER_TEST_ANALYSIS").is_some() {
            for _ in 0..200 {
                player.snapshot();
                if player.analysis(true).is_some_and(|d| d.samples > 0) {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            assert!(player.analysis(true).is_some_and(|d| d.samples > 0));
            assert!(player.analysis(false).is_none());
        }
        player.toggle_pause().unwrap();
        wait_for(&mut player, |s| s.paused);
        player.seek(1.).unwrap();
        wait_for(&mut player, |s| {
            s.paused && (s.position - 1.).abs() < 0.05 && !s.details.seeking
        });
        if let Some(path) = std::env::var_os("OPENPLAYER_TEST_SUB") {
            player.control(Control::LoadSubtitle(path.into())).unwrap();
            wait_for(&mut player, |s| s.details.subtitle_id.is_some());
        }
        let mut baseline = None;
        use effects::*;
        use std::path::PathBuf;
        let mut target = Presentation {
            scaler: "spline36",
            filter: Filter::default(),
            ..Presentation::SAFE
        };
        let mut smart_results = Vec::new();
        for (name, effects) in cases::cases() {
            if std::env::var_os("OPENPLAYER_TEST_SMART").is_some() && effects.smart.is_none() {
                continue;
            }
            let start = Instant::now();
            target.effects = effects;
            player.configure(target).unwrap();
            let pair = player.compare(target);
            thread::sleep(Duration::from_millis(120));
            eprintln!(
                "{name} {:?} {:?} {:?}",
                start.elapsed(),
                player.render_sample(true),
                player.snapshot().warnings
            );
            let (a, b) = pair.unwrap();
            assert_eq!(
                baseline.get_or_insert_with(|| a.clone()),
                &a,
                "Original changed after {name}"
            );
            assert_ne!(a, b, "{name} unchanged");
            if effects.smart.is_some() {
                assert!(
                    !smart_results.contains(&b),
                    "Smart Enhance adjustments had no effect for {name}"
                );
                smart_results.push(b.clone());
                let (without, with) = player.compare_to(target, Comparison::Smart).unwrap();
                // Native debanding can change its low-bit dither between redraws.
                if effects.deband == 0 {
                    assert!(with == b, "Smart Enhance restoration changed the frame");
                }
                if matches!(name, "smart-web" | "smart-cinema" | "smart-sharpen") {
                    assert_ne!(without, a, "disabling Smart Enhance removed the web preset");
                    assert_ne!(
                        without, with,
                        "Smart Enhance had no effect on the web preset"
                    );
                } else {
                    assert_eq!(without, a, "Smart Enhance did not fully bypass");
                }
            }
            for (key, data) in [("original", a), ("enhanced", b)] {
                std::fs::write(PathBuf::from(&dir).join(format!("{name}-{key}.png")), data)
                    .unwrap();
            }
        }
        target.effects = Effects::ORIGINAL;
        player.configure(target).unwrap();
    }

    #[test]
    #[ignore = "requires a real libmpv and a local media fixture at least 5 seconds long"]
    fn local_playback_lifecycle() {
        let library = std::env::var_os("OPENPLAYER_MPV_DLL").expect("libmpv library path");
        let clip = std::env::var_os("OPENPLAYER_TEST_MEDIA").expect("test fixture path");
        let mut player =
            Player::initialize(Path::new(&library), &[(c"vo", "null"), (c"ao", "null")]).unwrap();
        player
            .apply_options(&Options {
                decoder: Decoder::Auto,
                aspect: Aspect::Fit,
                deinterlace: Deinterlace::Auto,
                volume_cap: 200,
                audio_language: String::new(),
                subtitle_language: String::new(),
                font_size: 42,
                color: "#ffffff".into(),
                outline: 2,
                offset: 0,
                custom: String::new(),
            })
            .unwrap();
        assert!(player.open_stream("file:///clip.mp4").is_err());
        assert!(
            player
                .open_stream("https://user:pass@example.org/clip")
                .is_err()
        );
        if let Ok(url) = std::env::var("OPENPLAYER_TEST_STREAM") {
            player.open_stream(&url).unwrap();
            wait_for(&mut player, |state| {
                state.status == Status::Ready && state.position > 0.1
            });
        }
        eprintln!("Testing {:?}", player.state.version);
        if let Some(hdr) = std::env::var_os("OPENPLAYER_TEST_PQ") {
            player.open(Path::new(&hdr)).unwrap();
            let state = wait_for(&mut player, |s| {
                s.status == Status::Ready && s.position > 0.1
            });
            assert_eq!(state.details.transfer.as_deref(), Some("pq"));
            assert_eq!(state.details.primaries.as_deref(), Some("bt.2020"));
            assert_eq!(state.details.depth, Some(10));
        }
        player.open(Path::new(&clip)).unwrap();
        let first = wait_for(&mut player, |s| s.status == Status::Ready);
        if std::env::var_os("OPENPLAYER_TEST_PQ").is_some() {
            let s = wait_for(&mut player, |s| s.position > 0.1);
            assert_ne!(s.details.transfer.as_deref(), Some("pq"));
        }
        let default_aspect = player.string(c"video-aspect-override");
        for aspect in [
            Aspect::Wide,
            Aspect::Classic,
            Aspect::Cinema,
            Aspect::Stretch,
            Aspect::Fill,
            Aspect::Fit,
        ] {
            player.control(Control::Aspect(aspect)).unwrap();
        }
        assert_eq!(player.string(c"video-aspect-override"), default_aspect);
        assert_eq!(player.flag(c"keepaspect"), Some(true));
        assert_eq!(player.number(c"panscan"), Some(0.));
        let warnings = player.snapshot().warnings;
        assert!(
            !warnings.iter().any(|w| w.contains("deprecated")),
            "{warnings:?}"
        );
        let mut settings = Presentation {
            decoder: Decoder::Auto,
            scaler: "bilinear",
            display_motion: None,
            hdr_output: false,
            effects: Default::default(),
            filter: Filter::default(),
            tone: Tone::Auto,
            peak_nits: None,
        };
        player.configure(settings).unwrap();
        for tone in [
            Tone::Bt2390,
            Tone::Hable,
            Tone::Reinhard,
            Tone::Spline,
            Tone::Auto,
        ] {
            settings.tone = tone;
            player.configure(settings).unwrap();
        }
        settings.hdr_output = true;
        settings.peak_nits = Some(850);
        player.configure(settings).unwrap();
        assert_eq!(player.string(c"target-trc").as_deref(), Some("pq"));
        settings.hdr_output = false;
        settings.peak_nits = None;
        settings.decoder = Decoder::Sw;
        player.configure(settings).unwrap();
        assert_eq!(player.string(c"hwdec").as_deref(), Some("no"));
        player.open(Path::new(&clip)).unwrap();
        assert!(!player.state.decoder_known);
        assert!(player.state.decoder.is_none());
        assert!(player.generation() > first.generation);
        let state = wait_for(&mut player, |state| {
            state.status == Status::Ready && state.position > 0.1
        });
        assert!(state.duration.unwrap() >= 5.0);
        assert!(state.generation >= 2);
        assert_eq!(player.string(c"video-aspect-override"), default_aspect);
        assert!(state.decoder.is_none());
        if state.has_video {
            assert!(state.decoder_known);
            assert_eq!(player.string(c"hwdec-current").as_deref(), Some("no"));
        }
        let _sample = player.diagnostics(true);
        assert!(
            player
                .string(c"demuxer-lavf-o")
                .unwrap()
                .contains("protocol_whitelist=file")
        );
        player.toggle_pause().unwrap();
        wait_for(&mut player, |state| state.paused);
        player.seek(2.0).unwrap();
        wait_for(&mut player, |state| {
            !state.seek_pending && (state.position - 2.0).abs() < 0.1
        });
        player.seek(1.).unwrap();
        player.seek(3.).unwrap();
        player.seek(2.).unwrap();
        wait_for(&mut player, |state| {
            state.paused && !state.seek_pending && (state.position - 2.).abs() < 0.1
        });
        let writes = player.audio_events.writes;
        let _ = player.analysis(true);
        let _ = player.diagnostics(true);
        assert_eq!(writes, player.audio_events.writes);
        assert_eq!(player.string(c"replaygain").as_deref(), Some("no"));
        assert_eq!(player.number(c"ad-lavc-ac3drc"), Some(0.));
        let sub = std::env::temp_dir().join(format!("OpenPlayer-é-{}.srt", std::process::id()));
        std::fs::write(&sub, "1\n00:00:00,000 --> 00:00:03,000\nTest\n").unwrap();
        player.control(Control::LoadSubtitle(sub.clone())).unwrap();
        let selected = wait_for(&mut player, |s| {
            s.details.subtitles_visible
                && s.details.tracks.iter().any(|track| {
                    track.kind == "sub"
                        && Some(track.id) == s.details.subtitle_id
                        && track.external == Some(true)
                })
        });
        player.control(Control::Subtitle(None)).unwrap();
        wait_for(&mut player, |s| !s.details.subtitles_visible);
        player.control(Control::ToggleSubtitles).unwrap();
        wait_for(&mut player, |s| {
            s.details.subtitles_visible && s.details.subtitle_id == selected.details.subtitle_id
        });
        std::fs::remove_file(sub).unwrap();
        player.volume(250.).unwrap();
        assert_eq!(player.snapshot().volume, 200.);
        player.control(Control::Speed(1.25)).unwrap();
        player.control(Control::SubtitleDelay(0.1)).unwrap();
        player.control(Control::Aspect(Aspect::Cinema)).unwrap();
        player.control(Control::LoopA(1.)).unwrap();
        assert!(player.control(Control::LoopB(1.)).is_err());
        player.control(Control::LoopB(2.)).unwrap();
        settings.scaler = "spline36";
        player.configure(settings).unwrap();
        let after = player.snapshot();
        assert!(after.paused);
        assert_eq!(after.volume, 200.);
        assert_eq!(after.details.subtitle_id, selected.details.subtitle_id);
        let details = after.details;
        assert_eq!(details.loop_b, Some(2.));
        assert_eq!(details.speed, 1.25);
        assert!((details.subtitle_delay - 0.1).abs() < 0.00001);
        assert!(details.seekable);
        player.control(Control::ClearLoop).unwrap();
        player.volume(42.0).unwrap();
        player.toggle_mute().unwrap();
        wait_for(&mut player, |state| state.muted && state.volume == 42.0);
        player.set_mute(false).unwrap();
        player.set_mute(false).unwrap();
        wait_for(&mut player, |s| !s.muted && s.volume == 42.);
        let writes = player.audio_events.writes;
        player
            .open(Path::new(
                &std::env::var_os("OPENPLAYER_TEST_MEDIA").unwrap(),
            ))
            .unwrap();
        wait_for(&mut player, |s| {
            s.status == Status::Ready && s.volume == 42. && !s.muted
        });
        assert_eq!(player.audio_events.writes, writes);
        player.stop().unwrap();
        assert_eq!(player.snapshot().status, Status::Idle);
    }
}
