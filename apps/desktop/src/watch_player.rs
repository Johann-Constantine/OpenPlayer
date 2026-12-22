use openplayer_playback::{Control, Player, Status};
use openplayer_watch::{Local, Session, Timeline};
fn message(error: openplayer_playback::Error) -> String {
    error.to_string()
}
pub(crate) fn drive(room: &Session, player: &mut Player) -> Result<(), String> {
    let path = player.local_file().map(ToOwned::to_owned);
    let m = player.monitor();
    let streaming = room.receiving(m.generation);
    let generation = m.generation;
    let d = &m.details;
    let selected = d.subtitle_id.filter(|_| d.subtitles_visible);
    let embedded = |id| {
        d.tracks
            .iter()
            .find(|t| t.kind == "sub" && t.id == id && t.external == Some(false))
    };
    let caption = |id| match id {
        Some(id) => {
            embedded(id).map(|t| room.caption(Some(id), &t.language, &t.title, d.subtitle_delay))
        }
        None => Some(room.caption(None, "", "", d.subtitle_delay)),
    };
    let actual = Timeline {
        position: m.position,
        paused: m.paused,
        rate: d.speed,
        ended: m.status == Status::Ended,
        caption: caption(selected),
        ..Default::default()
    };
    let out = room.tick(Local {
        generation: m.generation,
        path: path.filter(|_| !matches!(m.status, Status::Idle | Status::Error)),
        duration: if d.seekable && m.has_video {
            m.duration.unwrap_or_default()
        } else {
            0.
        },
        fps: d.fps.unwrap_or_default(),
        actual,
        buffering: d.buffering,
        seeking: d.seeking || m.seek_pending,
    });
    if streaming && !room.receiving(generation) {
        return player.stop().map_err(message);
    }
    if let Some(wanted) = out.caption {
        if let Some(here) = caption(wanted.id)
            && here.language == wanted.language
            && here.title == wanted.title
        {
            if selected != wanted.id {
                player
                    .control(Control::Subtitle(wanted.id))
                    .map_err(message)?;
            }
            if (here.delay - wanted.delay).abs() > 0.0001 {
                player
                    .control(Control::SubtitleDelay(wanted.delay))
                    .map_err(message)?;
            }
        } else {
            room.warn("The host’s embedded subtitle is unavailable. Keeping your local choice.");
        }
    }
    if let Some(pos) = out.seek {
        player.seek(pos).map_err(message)?;
    }
    if let Some(speed) = out.rate {
        player.control(Control::Speed(speed)).map_err(message)?;
    }
    if let Some(paused) = out.paused {
        player.set_paused(paused).map_err(message)?;
    }
    Ok(())
}

#[cfg(test)]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn watch_local_players() {
    use openplayer_watch::{Action, Command, Config, Mode, Policy};
    use std::{path::PathBuf, time::Duration};
    let Some(file) = std::env::var_os("OPENPLAYER_ROOM_FIXTURE") else {
        return;
    };
    let file = PathBuf::from(file);
    let lib = PathBuf::from(std::env::var_os("OPENPLAYER_MPV_DLL").unwrap());
    let start = |name: &str, invite: String| {
        Session::start(Config {
            name: name.into(),
            invite,
            room: String::new(),
            direct: true,
            limit: 3,
            approval: name == "H" && std::env::var_os("OPENPLAYER_ROOM_STREAM").is_some(),
            mode: Mode::Everyone,
            policy: Policy::Continue,
            minutes: 10,
        })
        .unwrap()
    };
    let host = start("H", String::new());
    let mut a = Player::headless(&lib).unwrap();
    let mut b = Player::headless(&lib).unwrap();
    let sleep = || tokio::time::sleep(Duration::from_millis(60));
    for (player, volume) in [(&mut a, 35.), (&mut b, 70.)] {
        player.open(&file).unwrap();
        player.volume(volume).unwrap();
        for _ in 0..150 {
            if player.monitor().status == Status::Ready {
                break;
            }
            sleep().await;
        }
        player.set_paused(true).unwrap();
    }
    for _ in 0..170 {
        drive(&host, &mut a).unwrap();
        if host.view().linked && host.view().code.is_some() {
            break;
        }
        sleep().await;
    }
    let guest = start("G", host.view().code.unwrap());
    if std::env::var_os("OPENPLAYER_ROOM_STREAM").is_some() {
        b.stop().unwrap();
        host.command(Command::Share(a.generation())).unwrap();
        for _ in 0..150 {
            drive(&host, &mut a).unwrap();
            if host
                .view()
                .board
                .members
                .get(1)
                .is_some_and(|m| !m.approved)
            {
                host.command(Command::Send(Action::Admit(1))).unwrap();
            }
            if guest.view().extra.available {
                break;
            }
            sleep().await;
        }
        guest
            .receive(|url| {
                b.open_stream(url).map_err(message)?;
                Ok(b.generation())
            })
            .unwrap();
        assert!(b.local_file().is_none());
    } else {
        guest.command(Command::Verify).unwrap();
    }
    let mut phase = 0;
    for _ in 0..250 {
        drive(&host, &mut a).unwrap();
        drive(&guest, &mut b).unwrap();
        let x = a.snapshot();
        let y = b.snapshot();
        match phase {
            0 if guest.view().linked => {
                assert!(guest.intercept(Action::Seek(2.)).unwrap());
                phase = 1;
            }
            1 if (x.position - 2.).abs() < 0.1 && (y.position - 2.).abs() < 0.1 => {
                assert!(host.intercept(Action::Speed(1.25)).unwrap());
                assert!(host.intercept(Action::Pause(false)).unwrap());
                phase = 2;
            }
            2 if x.position > 3. && y.position > 3. && (x.position - y.position).abs() <= 0.15 => {
                assert!(guest.intercept(Action::Pause(true)).unwrap());
                phase = 3;
            }
            3 if x.paused && y.paused && (x.position - y.position).abs() <= 0.15 => {
                assert!((x.volume - 35.).abs() < 0.01 && (y.volume - 70.).abs() < 0.01);
                eprintln!(
                    "Local mpv paused at {:.3} and {:.3} s",
                    x.position, y.position
                );
                drop(guest);
                b.set_paused(false).unwrap();
                assert!(!b.snapshot().paused);
                return;
            }
            _ => {}
        }
        sleep().await;
    }
    panic!(
        "Playback phase {phase}, host {}, guest {}",
        host.view().state,
        guest.view().state
    );
}
