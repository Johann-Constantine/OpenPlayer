//! User-requested media analysis. Never decode while holding the player mutex.
use super::*;
use openplayer_playback::{
    dialogue,
    studio::{Edit, Report},
};
use serde::Deserialize;

static JOB: Mutex<()> = Mutex::new(());
static CANCEL: AtomicU64 = AtomicU64::new(0);

#[derive(Serialize)]
pub(super) struct StudioReport {
    #[serde(flatten)]
    report: Report,
    fingerprint: Option<String>,
}

#[tauri::command]
pub(super) async fn studio(
    state: tauri::State<'_, AppState>,
    generation: u64,
    edit: Edit,
) -> Result<StudioReport, String> {
    with_player(&state, |player| {
        if generation != player.generation() {
            return Err(openplayer_playback::Error::NoFile);
        }
        use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
        use sha2::{Digest, Sha256};
        let report = player.studio(edit)?;
        let fingerprint = player.local_file().map(|path| {
            URL_SAFE_NO_PAD.encode(Sha256::digest(path.as_os_str().as_encoded_bytes()))
        });
        Ok(StudioReport {
            report,
            fingerprint,
        })
    })
}

#[derive(Deserialize, Copy, Clone)]
#[serde(rename_all = "camelCase")]
pub(super) enum Kind {
    Transcript,
    Alignment,
    Loudness,
}
#[derive(Serialize)]
#[serde(untagged)]
pub(super) enum Output {
    Transcript(Vec<dialogue::Cue>),
    Alignment(dialogue::Alignment),
    Meter(dialogue::Meter),
}

fn canceled(app: &tauri::AppHandle, generation: u64, token: u64) -> bool {
    if token != CANCEL.load(Ordering::Acquire) {
        return true;
    }
    let state = app.state::<AppState>();
    state.runtime.try_lock().is_ok_and(|s| {
        s.player
            .as_ref()
            .is_none_or(|p| p.generation() != generation)
    })
}

#[tauri::command]
pub(super) async fn analyze_media(
    app: tauri::AppHandle,
    generation: u64,
    kind: Kind,
) -> Result<Output, String> {
    let token = CANCEL.load(Ordering::Acquire);
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = JOB
            .try_lock()
            .map_err(|_| "Finish the current analysis first")?;
        let binary = crate::ffmpeg()?;
        let state = app.state::<AppState>();
        let read = |sub| {
            with_player(&state, |p| {
                if p.generation() != generation {
                    return Err(openplayer_playback::Error::NoFile);
                }
                p.studio_source(sub)
            })
            .map_err(|_| {
                if sub {
                    "Select a local text subtitle track first."
                } else {
                    "Select a local audio track first."
                }
            })
        };
        let cancel = || canceled(&app, generation, token);
        match kind {
            Kind::Transcript => {
                dialogue::transcript(&binary, &read(true)?, &cancel).map(Output::Transcript)
            }
            Kind::Alignment => dialogue::align(&binary, &read(true)?, &read(false)?, &cancel)
                .map(Output::Alignment),
            Kind::Loudness => dialogue::meter(&binary, &read(false)?, &cancel).map(Output::Meter),
        }
    })
    .await
    .map_err(|_| "Unable to finish analysis")?
}

#[tauri::command]
pub(super) fn cancel_analysis() {
    CANCEL.fetch_add(1, Ordering::AcqRel);
}

#[tauri::command]
pub(super) async fn save_captions(
    app: tauri::AppHandle,
    generation: u64,
    delay: i32,
    rate: f64,
    styled: bool,
) -> Result<bool, String> {
    let token = CANCEL.load(Ordering::Acquire);
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = JOB
            .try_lock()
            .map_err(|_| "Finish the current analysis first")?;
        let binary = crate::ffmpeg()?;
        let source = with_player(&app.state::<AppState>(), |p| {
            if p.generation() != generation {
                return Err(openplayer_playback::Error::NoFile);
            }
            p.studio_source(true)
        })?;
        let extension = if styled { "ass" } else { "srt" };
        let Some(file) = app
            .dialog()
            .file()
            .add_filter("Subtitle copy", &[extension])
            .set_file_name(format!("Aligned.{extension}"))
            .blocking_save_file()
        else {
            return Ok(false);
        };
        let path = file.into_path().map_err(message)?;
        dialogue::export(&binary, &source, &path, rate, delay, &|| {
            canceled(&app, generation, token)
        })?;
        Ok(true)
    })
    .await
    .map_err(|_| "Could not save subtitle copy")?
}
