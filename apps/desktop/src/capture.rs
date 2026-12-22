//! One export at a time. Only selection and mpv frame readback need the playback mutex.
use super::{AppState, message};
use crate::export::{self, Mode, Recipe, Source, Stage};
use serde::Serialize;
use std::{
    fs,
    os::windows::ffi::OsStrExt,
    path::{Component, Path, Prefix},
    sync::{
        Mutex,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tauri::Manager;
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons};
use windows::{
    Win32::{
        Foundation::{GlobalFree, HANDLE, HWND},
        Storage::FileSystem::{
            GetDiskFreeSpaceExW, MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH, MoveFileExW,
        },
        System::{
            DataExchange::{CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData},
            Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock},
        },
    },
    core::PCWSTR,
};

#[derive(Default, Clone, Serialize)]
pub(super) struct Status {
    active: bool,
    phase: &'static str,
    progress: Option<f64>,
    result: String,
}
static STATUS: Mutex<Status> = Mutex::new(Status {
    active: false,
    phase: "",
    progress: None,
    result: String::new(),
});
static CANCEL: AtomicBool = AtomicBool::new(false);
static CLOSING: AtomicBool = AtomicBool::new(false);
static TIME: AtomicU64 = AtomicU64::new(0);
fn status() -> std::sync::MutexGuard<'static, Status> {
    STATUS.lock().unwrap_or_else(|e| e.into_inner())
}

pub(super) fn shutdown() {
    CLOSING.store(true, Ordering::Release);
    CANCEL.store(true, Ordering::Release);
    for _ in 0..45 {
        let active = {
            let s = status();
            s.active && s.phase != "Choose a destination"
        };
        if !active {
            break;
        }
        std::thread::sleep(Duration::from_millis(25));
    }
}

#[tauri::command]
pub(super) fn export_status() -> Status {
    let mut current = status().clone();
    if let Some(duration) = current.progress {
        current.progress =
            Some((TIME.load(Ordering::Relaxed) as f64 / 1e6 / duration).clamp(0., 1.));
    }
    current
}
#[tauri::command]
pub(super) fn cancel_export() {
    CANCEL.store(true, Ordering::Release)
}

fn phase(label: &'static str, duration: Option<f64>) -> Result<(), String> {
    if CANCEL.load(Ordering::Acquire) || CLOSING.load(Ordering::Acquire) {
        return Err("Export cancelled.".into());
    }
    let mut current = status();
    TIME.store(0, Ordering::Relaxed);
    current.phase = label;
    current.progress = duration;
    Ok(())
}

#[tauri::command]
pub(super) async fn find_opening(
    app: tauri::AppHandle,
    generation: u64,
) -> Result<export::Opening, String> {
    let path = app
        .dialog()
        .file()
        .set_title("Compare with another episode")
        .add_filter("Video", &["mp4", "mkv", "mov", "webm", "avi", "m4v"])
        .blocking_pick_file()
        .ok_or("Comparison cancelled.")?
        .into_path()
        .map_err(message)?;
    if !local(&path) {
        return Err("Choose a local video.".into());
    }
    let peer = path.canonicalize().map_err(message)?;
    let current = {
        let state = app.state::<AppState>();
        let runtime = state.lock()?;
        let player = runtime.player.as_ref().ok_or("Open a video first.")?;
        if player.generation() != generation {
            return Err("The video changed.".into());
        }
        player
            .local_file()
            .ok_or("Open a local episode first.")?
            .to_owned()
    };
    if !local(&peer) || !peer.is_file() || peer == current {
        return Err("Choose a different local episode.".into());
    }
    reserve()?;
    let result = tauri::async_runtime::spawn_blocking(move || {
        let stage = temp(&std::env::temp_dir())?;
        let tool = crate::ffmpeg()?;
        phase("Analyzing current episode", None)?;
        let a = export::envelope(&tool, &stage.0, &current, &CANCEL, &TIME)?;
        phase("Analyzing selected episode", None)?;
        let b = export::envelope(&tool, &stage.0, &peer, &CANCEL, &TIME)?;
        phase("Comparing opening audio", None)?;
        let matched = export::repeated(&a, &b, &CANCEL);
        phase("Finishing", None)?;
        matched.ok_or_else(|| "No confident match. Adjust the selection manually.".to_string())
    })
    .await
    .unwrap_or_else(|_| Err("Audio comparison failed.".into()));
    *status() = Status::default();
    result
}
fn reserve() -> Result<(), String> {
    {
        let mut s = status();
        if s.active || CLOSING.load(Ordering::Acquire) {
            return Err("Finish or cancel the current export first.".into());
        }
        CANCEL.store(false, Ordering::Release);
        *s = Status {
            active: true,
            phase: "Preparing",
            ..Default::default()
        };
    }
    Ok(())
}

#[tauri::command]
pub(super) async fn export_media(app: tauri::AppHandle, recipe: Recipe) -> Result<String, String> {
    reserve()?;
    let result = tauri::async_runtime::spawn_blocking(move || save(&app, recipe))
        .await
        .unwrap_or_else(|_| Err("Export interrupted. Check the output location.".into()));
    *status() = Status {
        result: match &result {
            Ok(s) | Err(s) => s.clone(),
        },
        ..Default::default()
    };
    result
}

fn temp(parent: &Path) -> Result<Stage, String> {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(message)?
        .as_nanos();
    let path = parent.join(format!(".openplayer-{}-{nonce}", std::process::id()));
    fs::create_dir(&path)
        .map_err(|_| "Could not create a temporary export folder. Choose a writable folder.")?;
    Ok(Stage(path))
}

fn save(app: &tauri::AppHandle, r: Recipe) -> Result<String, String> {
    let state = app.state::<AppState>();
    let is_frame = r.mode == Mode::Frame;
    let convert = is_frame && r.frame == "sdr";
    let name = format!("result.{}", r.format);
    let frame = if is_frame && !convert {
        Some(temp(&std::env::temp_dir())?)
    } else {
        None
    };
    let (source, duration, stamp, hlg) = {
        let mut runtime = state.lock()?;
        let player = runtime.player.as_mut().ok_or("Open a video first.")?;
        let snapshot = player.snapshot();
        if snapshot.generation != r.generation || !snapshot.has_video {
            return Err("The active video changed.".into());
        }
        let duration = snapshot.duration.unwrap_or_default();
        r.validate(duration)?;
        let stamp = if is_frame { snapshot.position } else { r.start };
        let file = player.local_file().map(Path::to_owned);
        let mut source = Source {
            file: file.unwrap_or_default(),
            audio: None,
            subtitle: None,
            delay: snapshot.details.subtitle_delay,
        };
        if let Some(stage) = frame.as_ref() {
            player
                .capture_still(&stage.0.join(&name), &r.frame)
                .map_err(message)?;
        } else {
            if source.file.as_os_str().is_empty() || !snapshot.details.seekable {
                return Err("Open a seekable local video for clip export.".into());
            }
            if convert
                && (snapshot.details.primaries.as_deref() != Some("bt.2020")
                    || !matches!(snapshot.details.transfer.as_deref(), Some("pq" | "hlg")))
            {
                return Err("Use HDR conversion with a BT.2020 PQ or HLG source.".into());
            }
            if let Some(id) = r.audio
                && !convert
                && r.mode != Mode::Gif
            {
                source.audio = Some(
                    player
                        .export_track("audio", id)
                        .map_err(|_| "Select an embedded audio track.")?
                        .0,
                );
            }
            if !convert && r.subtitles != "none" {
                let sub = snapshot
                    .details
                    .subtitle_id
                    .ok_or("Select a subtitle track first.")?;
                source.subtitle = Some(
                    player
                        .export_track("sub", sub)
                        .map_err(|_| "Choose an embedded or local text subtitle.")?,
                );
            }
        }
        (
            source,
            duration,
            stamp,
            snapshot.details.transfer.as_deref() == Some("hlg"),
        )
    };
    let tool = if is_frame && !convert {
        None
    } else {
        Some(crate::ffmpeg()?)
    };
    let bytes = fs::metadata(&source.file).map_or(0, |m| m.len());
    let need = r.estimate(bytes, duration).saturating_add(8 * 1024 * 1024);
    phase("Choose a destination", None)?;
    let path = app
        .dialog()
        .file()
        .set_title("Save export")
        .set_file_name(format!(
            "OpenPlayer-{:010}.{}",
            (stamp * 1000.) as u64,
            r.format
        ))
        .add_filter("Export", &[&r.format])
        .blocking_save_file()
        .ok_or("Save cancelled.")?
        .into_path()
        .map_err(message)?;
    let parent = path.parent().ok_or("Choose a local folder.")?;
    if !local(&path)
        || !local(&parent.canonicalize().map_err(message)?)
        || !path
            .extension()
            .is_some_and(|s| s.eq_ignore_ascii_case(&r.format))
        || path
            .file_name()
            .is_none_or(|n| n.to_string_lossy().contains([':', '\r', '\n']))
    {
        return Err(format!("Choose a local .{} file.", r.format));
    }
    let previous = existing(&path, &source.file)?;
    if previous.is_some()
        && !app
            .dialog()
            .message("Replace this existing file after verifying the new export?")
            .title("Replace file")
            .buttons(MessageDialogButtons::OkCancel)
            .blocking_show()
    {
        return Err("Save cancelled.".into());
    }
    phase("Preparing export", None)?;
    if available(parent)? < need {
        return Err("Not enough free space. Try a shorter selection or another drive.".into());
    }
    let stage = temp(parent)?;
    let result = stage.0.join(name);
    let mut summary = String::new();
    if let Some(frame) = frame {
        fs::copy(frame.0.join(format!("result.{}", r.format)), &result)
            .map_err(|_| "Could not save this frame. Try PNG.")?;
    }
    if let Some(tool) = tool.as_ref().filter(|_| convert) {
        phase("Encoding", None)?;
        export::run(
            &mut export::hdr_png(tool, &stage.0, &source.file, stamp, hlg),
            &CANCEL,
            &TIME,
        )?;
    } else if let Some(tool) = tool {
        let mut plans = r.plan(&tool, &source, &stage.0)?;
        let mut encode = plans.pop().ok_or("Invalid export plan.")?;
        for mut extract in plans {
            phase("Preparing subtitles", None)?;
            export::run(&mut extract, &CANCEL, &TIME)
                .map_err(|_| "Could not extract text. Select an SRT or ASS track.")?;
        }
        phase("Encoding", Some(r.duration()))?;
        export::run(&mut encode, &CANCEL, &TIME)?;
        phase("Checking output", Some(r.duration()))?;
        let seconds = export::run(&mut export::verify(&tool, &stage.0, &r), &CANCEL, &TIME)?;
        if seconds <= 0.
            || (r.mode != Mode::Copy
                && (seconds - r.duration()).abs() > 0.25 + 1. / r.fps.max(1) as f64)
        {
            return Err("Output duration failed verification. Try another format.".into());
        }
        summary = format!(" · {seconds:.2} s");
    }
    phase("Finalizing", None)?;
    if !result.metadata().is_ok_and(|m| m.len() > 0) || existing(&path, &source.file)? != previous {
        return Err("The destination changed or the export was empty. Nothing replaced.".into());
    }
    let mut flags = MOVEFILE_WRITE_THROUGH;
    if previous.is_some() {
        flags |= MOVEFILE_REPLACE_EXISTING;
    }
    let from = wide(&result);
    let to = wide(&path);
    // SAFETY: both paths are terminated and live throughout this same-directory move.
    unsafe { MoveFileExW(PCWSTR(from.as_ptr()), PCWSTR(to.as_ptr()), flags) }
        .map_err(|_| "Could not finalize the file. Check permissions and close other copies.")?;
    if r.clipboard {
        summary.push_str(if copy_file(state.parent, &to).is_ok() {
            " · File copied"
        } else {
            " · Clipboard busy, saved to disk only"
        });
    }
    Ok(format!(
        "Saved {}{summary}",
        path.file_name().unwrap_or_default().to_string_lossy()
    ))
}

fn local(path: &Path) -> bool {
    path.is_absolute()
        && matches!(path.components().next(),Some(Component::Prefix(p)) if matches!(p.kind(), Prefix::Disk(_) | Prefix::VerbatimDisk(_)))
}

fn existing(path: &Path, source: &Path) -> Result<Option<(SystemTime, u64)>, String> {
    match path.symlink_metadata() {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Ok(m) if m.is_file() && path.canonicalize().map_err(message)? != source => {
            Ok(Some((m.modified().map_err(message)?, m.len())))
        }
        _ => Err("Choose a different destination. The original cannot be replaced.".into()),
    }
}

fn wide(path: &Path) -> Vec<u16> {
    path.as_os_str().encode_wide().chain([0]).collect()
}

fn available(path: &Path) -> Result<u64, String> {
    let dir = wide(path);
    let mut bytes = 0;
    // SAFETY: the input is a live, NUL-terminated directory and the output is writable.
    unsafe { GetDiskFreeSpaceExW(PCWSTR(dir.as_ptr()), Some(&mut bytes), None, None) }
        .map_err(message)?;
    Ok(bytes)
}

/// CF_HDROP references the user's permanent export, avoiding expiring clipboard files.
fn copy_file(hwnd: isize, path: &[u16]) -> Result<(), ()> {
    // DROPFILES is five little-endian 32-bit fields, followed by a double-NUL path list.
    let mut data = vec![20u16, 0, 0, 0, 0, 0, 0, 0, 1, 0];
    data.extend_from_slice(path);
    data.push(0);
    // SAFETY: bounded HGLOBAL allocated here, copied while locked, ownership transferred
    // only on successful SetClipboardData. Open and close happen on the same thread.
    unsafe {
        let mem = GlobalAlloc(GMEM_MOVEABLE, data.len() * 2).map_err(|_| ())?;
        let ptr = GlobalLock(mem);
        if ptr.is_null() {
            let _ = GlobalFree(Some(mem));
            return Err(());
        }
        std::ptr::copy_nonoverlapping(data.as_ptr(), ptr.cast::<u16>(), data.len());
        let _ = GlobalUnlock(mem);
        if OpenClipboard(Some(HWND(hwnd as _))).is_ok() {
            let transferred =
                EmptyClipboard().is_ok() && SetClipboardData(15, Some(HANDLE(mem.0))).is_ok();
            let _ = CloseClipboard();
            if transferred {
                return Ok(());
            }
        }
        let _ = GlobalFree(Some(mem));
        Err(())
    }
}
