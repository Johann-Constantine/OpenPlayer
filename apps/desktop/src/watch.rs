//! Native session pump. GUI throttling, including WebView minimization, cannot stall it.
use super::{AppState, Runtime, message};
use crate::watch_player::drive;
use openplayer_playback::Control;
use openplayer_watch::{Command, Config, Session};
use std::time::Duration;
use tauri::Manager;

#[tauri::command]
pub(super) async fn watch_start(app: tauri::AppHandle, config: Config) -> Result<(), String> {
    let state = app.state::<AppState>();
    let serial = {
        let mut r = state.lock()?;
        if r.watch.is_some() {
            return Err("Leave the current room first".into());
        }
        let session = Session::start(config)?;
        r.watch_id += 1;
        r.watch = Some(session);
        r.watch_id
    };
    tauri::async_runtime::spawn(async move {
        loop {
            {
                let state = app.state::<AppState>();
                let Ok(mut runtime) = state.lock() else {
                    break;
                };
                if runtime.watch_id != serial {
                    break;
                }
                let Runtime { player, watch, .. } = &mut *runtime;
                let Some(room) = watch else {
                    break;
                };
                if let Some(player) = player
                    && let Err(e) = drive(room, player)
                {
                    room.warn(&e);
                }
            }
            tokio::time::sleep(Duration::from_millis(60)).await;
        }
    });
    Ok(())
}

#[tauri::command]
pub(super) async fn watch_action(
    state: tauri::State<'_, AppState>,
    cmd: Command,
) -> Result<(), String> {
    state
        .lock()?
        .watch
        .as_ref()
        .ok_or("Room closed")?
        .command(cmd)
}
#[tauri::command]
pub(super) async fn watch_leave(state: tauri::State<'_, AppState>) -> Result<(), String> {
    let mut r = state.lock()?;
    let Some(session) = r.watch.take() else {
        return Ok(());
    };
    if let Some(player) = &mut r.player {
        if session.receiving(player.generation()) {
            player.stop().map_err(message)?;
        } else if let Some(rate) = session.restore() {
            player.control(Control::Speed(rate)).map_err(message)?;
        }
    }
    Ok(())
}
#[tauri::command]
pub(super) async fn watch_qr(state: tauri::State<'_, AppState>) -> Result<Vec<String>, String> {
    state.lock()?.watch.as_ref().ok_or("Room closed")?.qr()
}

#[tauri::command]
pub(super) async fn watch_receive(state: tauri::State<'_, AppState>) -> Result<(), String> {
    let mut r = state.lock()?;
    let Runtime { player, watch, .. } = &mut *r;
    let player = player.as_mut().ok_or("Player is unavailable")?;
    watch.as_ref().ok_or("Room closed")?.receive(|url| {
        player.open_stream(url).map_err(message)?;
        Ok(player.generation())
    })
}
#[tauri::command]
pub(super) fn watch_messages(
    state: tauri::State<'_, AppState>,
) -> Result<Vec<openplayer_watch::Post>, String> {
    Ok(state
        .lock()?
        .watch
        .as_ref()
        .ok_or("Room closed")?
        .messages())
}
