//! libmpv client and playback state. Platform-specific surfaces provide a native handle.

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

struct Api {
    create: unsafe extern "C" fn() -> *mut c_void,
    initialize: unsafe extern "C" fn(*mut c_void) -> c_int,
    terminate: unsafe extern "C" fn(*mut c_void),
    set_option: unsafe extern "C" fn(*mut c_void, *const c_char, *const c_char) -> c_int,
    set_property: unsafe extern "C" fn(*mut c_void, *const c_char, *const c_char) -> c_int,
    get_property: unsafe extern "C" fn(*mut c_void, *const c_char, c_int, *mut c_void) -> c_int,
    get_string: unsafe extern "C" fn(*mut c_void, *const c_char) -> *mut c_char,
    free: unsafe extern "C" fn(*mut c_void),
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
                create: *library.get(b"mpv_create")?,
                initialize: *library.get(b"mpv_initialize")?,
                terminate: *library.get(b"mpv_terminate_destroy")?,
                set_option: *library.get(b"mpv_set_option_string")?,
                set_property: *library.get(b"mpv_set_property_string")?,
                get_property: *library.get(b"mpv_get_property")?,
                get_string: *library.get(b"mpv_get_property_string")?,
                free: *library.get(b"mpv_free")?,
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
    #[error("Playback values must be finite")]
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
    pub file_name: Option<String>,
    pub position: f64,
    pub duration: Option<f64>,
    pub paused: bool,
    pub volume: f64,
    pub muted: bool,
    pub has_video: bool,
    pub decoder: Option<String>,
    pub error: Option<String>,
}

impl Default for Playback {
    fn default() -> Self {
        Self {
            status: Status::Idle,
            file_name: None,
            position: 0.0,
            duration: None,
            paused: true,
            volume: 75.0,
            muted: false,
            has_video: false,
            decoder: None,
            error: None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Presentation {
    pub hardware_decode: bool,
    pub scaler: &'static str,
    pub hdr_output: bool,
    pub peak_nits: Option<u32>,
}

pub struct Player {
    api: Api,
    handle: NonNull<c_void>,
    state: Playback,
    requested_id: Option<i64>,
    active_id: Option<i64>,
}

// The libmpv client handle can move between threads. &mut self serializes the event
// consumer, and the desktop keeps the player under a mutex.
unsafe impl Send for Player {}

impl Player {
    pub fn new(path: &Path, parent_window: isize) -> Result<Self, Error> {
        let wid = (parent_window as usize).to_string();
        Self::initialize(
            path,
            &[
                (c"wid", &wid),
                (c"vo", "gpu-next"),
                (c"gpu-api", "d3d11"),
                (c"gpu-context", "d3d11"),
                (c"hwdec", "d3d11va"),
            ],
        )
    }

    fn initialize(path: &Path, video_options: &[(&CStr, &str)]) -> Result<Self, Error> {
        let api = Api::load(path)?;
        let handle = NonNull::new(unsafe { (api.create)() }).ok_or(Error::Create)?;
        let player = Self {
            api,
            handle,
            state: Playback::default(),
            requested_id: None,
            active_id: None,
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
            (c"volume-max", "100"),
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
            let value = CString::new(value).expect("static option or native handle");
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
        Ok(player)
    }

    pub fn configure(&mut self, settings: Presentation) -> Result<(), Error> {
        let hint = if settings.hdr_output { "yes" } else { "no" };
        let transfer = if settings.hdr_output { "pq" } else { "srgb" };
        let primaries = if settings.hdr_output {
            "bt.2020"
        } else {
            "bt.709"
        };
        let peak = if settings.hdr_output {
            settings
                .peak_nits
                .map_or_else(|| "auto".into(), |nits| nits.clamp(100, 10_000).to_string())
        } else {
            "100".into()
        };
        let decoder = if settings.hardware_decode {
            "d3d11va"
        } else {
            "no"
        };

        self.set(c"target-colorspace-hint", hint)?;
        self.set(c"target-trc", transfer)?;
        self.set(c"target-prim", primaries)?;
        self.set(c"target-peak", &peak)?;
        self.set(c"scale", settings.scaler)?;
        self.set(c"hwdec", decoder)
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
        self.receive_events();
        self.command(&["loadfile", path, "replace"])?;
        self.requested_id = self.property::<i64>(c"playlist/0/id", 4);
        self.active_id = None;
        self.state.status = Status::Loading;
        self.state.file_name = Some(name.to_owned());
        self.state.position = 0.0;
        self.state.duration = None;
        self.state.has_video = false;
        self.state.decoder = None;
        self.state.error = None;
        self.set(c"pause", "no")
    }

    pub fn stop(&mut self) -> Result<(), Error> {
        self.command(&["stop"])?;
        self.requested_id = None;
        self.active_id = None;
        self.state = Playback {
            volume: self.state.volume,
            muted: self.state.muted,
            ..Playback::default()
        };
        Ok(())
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
        self.command(&["seek", &target.to_string(), "absolute", "exact"])
    }

    pub fn volume(&mut self, volume: f64) -> Result<(), Error> {
        if !volume.is_finite() {
            return Err(Error::InvalidValue);
        }
        self.set(c"volume", &volume.clamp(0.0, 100.0).to_string())
    }

    pub fn toggle_mute(&mut self) -> Result<(), Error> {
        self.command(&["cycle", "mute"])
    }

    pub fn snapshot(&mut self) -> Playback {
        self.receive_events();
        self.state.volume = self.number(c"volume").unwrap_or(self.state.volume);
        self.state.muted = self.flag(c"mute").unwrap_or(false);
        if matches!(self.state.status, Status::Ready | Status::Ended) {
            self.state.duration = self.number(c"duration").filter(|value| *value > 0.0);
            self.state.position = self.number(c"time-pos").unwrap_or(self.state.position);
            self.state.paused = self.flag(c"pause").unwrap_or(true);
            self.state.has_video = self.string(c"video-format").is_some();
            self.state.decoder = self.string(c"hwdec-current").filter(|value| value != "no");
            self.state.status = if self.flag(c"eof-reached").unwrap_or(false) {
                Status::Ended
            } else {
                Status::Ready
            };
        }
        self.state.clone()
    }

    fn require_loaded(&mut self) -> Result<(), Error> {
        self.receive_events();
        if matches!(self.state.status, Status::Ready | Status::Ended) {
            return Ok(());
        }
        Err(Error::NoFile)
    }

    fn receive_events(&mut self) {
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
                                self.state.status = Status::Error;
                                self.state.has_video = false;
                                self.state.error = Some(self.api.describe(end.error));
                            }
                            END_EOF if self.state.status == Status::Loading => {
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
    use super::*;
    use std::{
        thread,
        time::{Duration, Instant},
    };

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

    #[test]
    #[ignore = "requires a real libmpv and a local media fixture at least 5 seconds long"]
    fn local_playback_lifecycle() {
        let library = std::env::var_os("OPENPLAYER_MPV_DLL").expect("libmpv library path");
        let clip = std::env::var_os("OPENPLAYER_TEST_MEDIA").expect("test fixture path");
        let mut player =
            Player::initialize(Path::new(&library), &[(c"vo", "null"), (c"ao", "null")]).unwrap();
        player.open(Path::new(&clip)).unwrap();
        let state = wait_for(&mut player, |state| {
            state.status == Status::Ready && state.position > 0.1
        });
        assert!(state.duration.unwrap() >= 5.0);
        player.toggle_pause().unwrap();
        wait_for(&mut player, |state| state.paused);
        player.seek(2.0).unwrap();
        wait_for(&mut player, |state| (state.position - 2.0).abs() < 0.1);
        player.volume(42.0).unwrap();
        player.toggle_mute().unwrap();
        wait_for(&mut player, |state| state.muted && state.volume == 42.0);
        player.stop().unwrap();
        assert_eq!(player.snapshot().status, Status::Idle);
    }
}
