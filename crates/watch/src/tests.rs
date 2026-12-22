use super::*;
use tokio::time::{Duration, sleep};

pub(crate) fn config(name: &str, invite: &str) -> Config {
    Config {
        name: name.into(),
        room: "Film night".into(),
        direct: true,
        limit: 5,
        approval: false,
        mode: Mode::Everyone,
        policy: Policy::Continue,
        minutes: 10,
        invite: invite.into(),
    }
}
fn local(file: &str, generation: u64) -> Local {
    Local {
        generation,
        path: Some(file.into()),
        duration: 400.,
        fps: 24.,
        actual: Timeline {
            position: 9.,
            ..Default::default()
        },
        buffering: false,
        seeking: false,
    }
}
async fn wait(check: impl Fn() -> bool) {
    for _ in 0..250 {
        if check() {
            return;
        }
        sleep(Duration::from_millis(40)).await;
    }
    panic!("room transition timed out");
}
async fn linked(s: &Session, path: &str, generation: u64) {
    wait(|| {
        s.tick(local(path, generation));
        s.view().linked
    })
    .await;
}
#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn three_real_quic_peers_and_concurrent_room() {
    let host = Session::start(config("Host", "")).unwrap();
    let other = Session::start(config("Elsewhere", "")).unwrap();
    wait(|| host.view().code.is_some() && other.view().code.is_some()).await;
    linked(&host, "Cargo.toml", 1).await;
    let code = host.view().code.unwrap();
    assert!(!host.qr().unwrap().is_empty());
    assert!(
        net::decode(&code, true)
            .unwrap()
            .addr
            .addrs
            .iter()
            .all(iroh::TransportAddr::is_ip)
    );
    let guest = Session::start(config("A", &code)).unwrap();
    guest.command(Command::Verify).unwrap();
    linked(&guest, "Cargo.toml", 1).await;
    assert!(guest.view().board.line.paused);
    assert_eq!(guest.view().board.members[1].path, "Direct");
    guest.intercept(Action::Pause(false)).unwrap();
    wait(|| !host.view().board.line.paused).await;
    assert_eq!(host.tick(local("Cargo.toml", 1)).paused, Some(false));
    let third = Session::start(config("B", &code)).unwrap();
    third.command(Command::Verify).unwrap();
    wait(|| {
        third.tick(local("src/lib.rs", 1));
        third.view().state.starts_with("Different file")
    })
    .await;
    assert!(!third.view().linked);
    linked(&third, "Cargo.toml", 2).await;
    assert!(!third.view().board.line.paused);
    assert_eq!(host.view().board.members.len(), 3);
    assert_eq!(other.view().board.members.len(), 1);
    third.intercept(Action::Seek(51.)).unwrap();
    wait(|| guest.view().board.line.position == 51.).await;
    assert!(guest.tick(local("Cargo.toml", 1)).seek.unwrap() >= 51.);
    host.command(Command::Send(Action::Remove(third.view().id)))
        .unwrap();
    wait(|| third.view().state == "Access denied").await;
    assert!(!third.intercept(Action::Pause(true)).unwrap());
    host.command(Command::Revoke).unwrap();
    let late = Session::start(config("C", &code)).unwrap();
    wait(|| late.view().state.contains("revoked")).await;
    host.command(Command::Rotate).unwrap();
    assert_ne!(host.view().code.unwrap(), code);
    drop(host);
    wait(|| guest.view().state == "Room closed").await;
    assert!(!guest.intercept(Action::Pause(false)).unwrap());
}
#[tokio::test]
async fn approval_cancel_and_reconnect() {
    let mut conf = config("Host", "");
    conf.approval = true;
    let host = Session::start(conf).unwrap();
    wait(|| host.view().code.is_some()).await;
    linked(&host, "Cargo.toml", 1).await;
    let guest = Session::start(config("guest", &host.view().code.unwrap())).unwrap();
    wait(|| guest.view().state == "Waiting for approval").await;
    assert!(guest.inner.lock().unwrap().key.is_none());
    host.command(Command::Send(Action::Admit(1))).unwrap();
    guest.command(Command::Verify).unwrap();
    linked(&guest, "Cargo.toml", 1).await;
    guest.command(Command::Verify).unwrap();
    guest.tick(local("Cargo.toml", 1));
    guest.command(Command::Cancel).unwrap();
    assert!(guest.view().progress.is_none() && !guest.view().linked);
    guest.command(Command::Verify).unwrap();
    linked(&guest, "Cargo.toml", 1).await;
    // Simulate loss of the current stream without destroying the guest endpoint.
    guest.inner.lock().unwrap().interrupt = true;
    wait(|| guest.view().attempt >= 2).await;
    linked(&guest, "Cargo.toml", 1).await;
    assert_eq!(guest.view().id, 1);
    drop(guest);
    wait(|| host.view().board.members.len() == 1).await;
}
#[test]
fn authority_holds_and_media_fences() {
    let mut c = Core::new(config("owner", "")).unwrap();
    c.board
        .members
        .push(room::Member::new(5, "guest".into(), true));
    c.board
        .members
        .push(room::Member::new(6, "other".into(), true));
    for m in &mut c.board.members {
        m.ready = true;
    }
    c.duration = 180.;
    c.board.mode = Mode::Host;
    assert!(c.action(5, Action::Seek(77.), false).is_err());
    c.board.mode = Mode::Approval;
    c.action(5, Action::Seek(77.), false).unwrap();
    assert_eq!(c.board.line.position, 0.);
    c.action(0, Action::Decide(5, true), false).unwrap();
    assert_eq!(c.board.line.position, 77.);
    c.board.mode = Mode::Custom;
    c.action(0, Action::Rights(5, 2), false).unwrap();
    assert!(c.action(5, Action::Speed(2.), false).is_err());
    c.action(5, Action::Seek(44.), false).unwrap();
    c.board.mode = Mode::Everyone;
    c.action(6, Action::Seek(3.), false).unwrap();
    assert_eq!(c.board.line.position, 3.);
    assert!(c.action(5, Action::Seek(f64::NAN), false).is_err());
    c.action(0, Action::Pause(false), false).unwrap();
    c.board.policy = Policy::Wait;
    c.board.members[1].buffering = true;
    c.ready_check(10);
    c.ready_check(1200);
    assert!(!c.board.line.paused);
    c.ready_check(1300);
    assert!(c.board.holding && c.board.line.paused);
    c.board.members[1].buffering = false;
    c.ready_check(1500);
    assert!(!c.board.line.paused);
    c.replace(None);
    assert!(!c.board.members[1].ready);
    assert!(c.action(5, Action::Seek(3.), false).is_err());
}
#[test]
fn simulated_30_minutes() {
    // Synthetic rendering quantization and unequal processing delays. Timestamps in ms.
    let mut reference = vec![None; 30_001];
    for (fps, delay, ppm) in [(24., 15., 83.), (60., 41., -120.)] {
        let mut clock = Clock::default();
        let mut follower = Follower::default();
        let mut pos = 0.;
        let mut rate = 1.;
        let mut maximum = 0f64;
        let mut recovery = None;
        let mut arrived = None;
        let mut target = Timeline::default();
        let mut lost = 0;
        let mut packets = 0;
        for tick in 1..=30_000u64 {
            let now = tick * 60;
            let peer = |n: u64| (75000. + n as f64 * (1. + ppm / 1e6)) as u64;
            if (900000..930000).contains(&now) {
                continue;
            }
            pos += 60. * rate * (1. + ppm / 1e6);
            if tick % 7 == 0 {
                packets += 1;
                if packets % 50 == 1 {
                    lost += 1;
                } else {
                    // 150 ms each way plus deterministic asymmetric jitter.
                    let one_way = 150 + tick % 11;
                    clock.observe(
                        peer(now - 300 - tick % 11),
                        now - one_way,
                        now - one_way,
                        peer(now),
                    );
                    target = Timeline {
                        stamp: now - one_way,
                        position: (now - one_way) as f64 / 1000.,
                        paused: false,
                        ..Default::default()
                    };
                    if now >= 930000 {
                        arrived.get_or_insert(now);
                    }
                }
            }
            if target.paused || now >= 930000 && arrived.is_none() {
                continue;
            }
            let mut t = target.clone();
            t.position = t.at(peer(now) as f64 + clock.offset);
            let sampled = ((pos - delay) * fps / 1000_f64).floor() / fps;
            let step = follower.follow(
                now,
                &t,
                &Timeline {
                    position: sampled,
                    rate,
                    paused: false,
                    ..Default::default()
                },
                false,
            );
            if let Some(v) = step.rate {
                rate = v;
            }
            if let Some(v) = step.seek {
                pos = v * 1000.;
            }
            // Measure the displayed sample before applying this tick's correction.
            let display = sampled * 1000.;
            let gap = (now as f64 - display).abs();
            if let Some(joined) = arrived
                && gap <= 150.
            {
                recovery.get_or_insert(now - joined);
            }
            if now >= 3000 && (!(930000..933000).contains(&now) || recovery.is_some()) {
                maximum = maximum.max(gap);
                let first = reference[tick as usize].get_or_insert(display);
                maximum = maximum.max((*first - display).abs());
            }
        }
        println!(
            "{fps} fps, {lost} snapshots lost, peak {maximum:.2} ms, recovery {recovery:?} ms"
        );
        assert!(lost * 50 >= packets);
        assert!(maximum <= 150. && recovery.unwrap() <= 3000);
    }
}
#[test]
fn subtitle_privacy_and_drift_bands() {
    let s = Session {
        inner: Arc::new(Mutex::new(Core::new(config("A", "")).unwrap())),
        stop: CancellationToken::new(),
    };
    let cap = s.caption(Some(1), "en", "private episode", 0.2);
    assert!(!serde_json::to_string(&cap).unwrap().contains("private"));
    assert_ne!(cap, s.caption(Some(2), "tr", "private episode", 0.2));
    let mut f = Follower::default();
    let mut local = Timeline {
        position: 1.,
        paused: false,
        rate: 1.25,
        ..Default::default()
    };
    let mut goal = local.clone();
    for (gap, want) in [(0.05, 1.25), (0.15, 1.26875), (0.45, 1.3125), (0., 1.25)] {
        goal.position = 1. + gap;
        if let Some(rate) = f.follow(100, &goal, &local, false).rate {
            local.rate = rate;
        }
        assert!((local.rate - want).abs() < 1e-6);
    }
}

#[test]
fn only_acked_matching_video_can_follow_and_captions_are_opt_in() {
    let mut c = Core::new(config("Guest", "")).unwrap();
    c.host = false;
    c.connected = true;
    c.board.members[0].ready = true;
    c.generation = Some(1);
    let proof = Proof {
        digest: [7; 32],
        duration: 400000,
        fps: 24000,
    };
    let wrong = Proof {
        digest: [9; 32],
        ..proof
    };
    assert_ne!(
        proof.compare(&Proof {
            duration: 403000,
            ..proof
        }),
        "Ready"
    );
    assert_ne!(
        proof.compare(&Proof {
            fps: 25000,
            ..proof
        }),
        "Ready"
    );
    c.proof = Some(proof);
    c.acknowledged = Some(wrong);
    let cap = Caption {
        id: Some(1),
        language: "eng".into(),
        delay: 0.3,
        ..Default::default()
    };
    c.board.line.caption = Some(cap.clone());
    assert!(c.tick(local("Cargo.toml", 1)).seek.is_none());
    assert!(!c.linked);
    c.acknowledged = c.proof;
    assert!(c.tick(local("Cargo.toml", 1)).caption.is_none());
    c.follow = true;
    assert_eq!(c.tick(local("Cargo.toml", 1)).caption, Some(cap));
    c.connected = false;
    let correction = c.tick(local("Cargo.toml", 1));
    assert!(correction.paused.is_none() && correction.seek.is_none());
    assert_eq!(correction.rate, Some(1.));
}

#[test]
fn end_replay_and_delegated_replacement_reset_the_timeline() {
    let mut c = Core::new(config("Host", "")).unwrap();
    c.connected = true;
    c.generation = Some(1);
    c.proof = Some(Proof {
        digest: [8; 32],
        duration: 400000,
        fps: 24000,
    });
    let mut sample = local("Cargo.toml", 1);
    sample.actual.ended = true;
    sample.actual.position = 400.;
    c.tick(sample);
    assert!(c.board.line.ended && c.board.line.paused);
    c.action(0, Action::Pause(false), false).unwrap();
    assert_eq!(c.tick(local("Cargo.toml", 1)).seek, Some(0.));
    c.board.mode = Mode::Custom;
    c.board
        .members
        .push(room::Member::new(1, "Other".into(), true));
    c.action(0, Action::Rights(1, 8), false).unwrap();
    c.registry.proofs.insert(
        1,
        Proof {
            digest: [9; 32],
            ..c.proof.unwrap()
        },
    );
    c.action(1, Action::Replace, false).unwrap();
    c.tick(local("Cargo.toml", 1));
    assert_eq!(c.board.media, 2);
    assert!(!c.linked);
    c.action(0, Action::Replace, false).unwrap();
    c.tick(local("Cargo.toml", 1));
    assert!(c.linked);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn direct_media_and_private_posts() {
    use tokio::{
        io::{AsyncReadExt, AsyncWriteExt},
        net::TcpStream,
    };
    let mut cfg = config("Host", "");
    cfg.approval = true;
    let host = Session::start(cfg).unwrap();
    wait(|| host.view().code.is_some()).await;
    linked(&host, "Cargo.toml", 1).await;
    let guest = Session::start(config("İpek", &host.view().code.unwrap())).unwrap();
    assert!(host.command(Command::Share(8)).is_err());
    host.command(Command::Share(1)).unwrap();
    wait(|| host.view().board.members.len() == 2).await;
    assert!(!guest.view().extra.available);
    host.command(Command::Send(Action::Admit(1))).unwrap();
    wait(|| guest.view().extra.available).await;
    assert!(guest.command(Command::Post("<img>".into())).is_err());
    guest.command(Command::Post("سلام 👋".into())).unwrap();
    assert!(guest.command(Command::Post("spam".into())).is_err());
    wait(|| guest.messages().len() == 1).await;
    assert_eq!(host.messages()[0].name, "İpek");
    let mut address = String::new();
    guest
        .receive(|url| {
            address = url.to_owned();
            Ok(2)
        })
        .unwrap();
    let (host_port, token) = address
        .strip_prefix("http://")
        .unwrap()
        .split_once('/')
        .unwrap();
    let mut sock = TcpStream::connect(host_port).await.unwrap();
    sock.write_all(
        format!("GET /{token} HTTP/1.1\r\nHost: {host_port}\r\nRange: bytes=4-38\r\n\r\n")
            .as_bytes(),
    )
    .await
    .unwrap();
    let mut reply = String::new();
    sock.read_to_string(&mut reply).await.unwrap();
    assert!(reply.starts_with("HTTP/1.1 206"));
    assert!(reply.ends_with(&include_str!("../Cargo.toml")[4..39]));
    wait(|| {
        let mut l = local("", 2);
        l.path = None;
        guest.tick(l);
        guest.view().linked
    })
    .await;
    assert!(host.view().extra.sent > 0);
    host.tick(local("src/lib.rs", 2));
    wait(|| !guest.view().extra.available).await;
    assert!(!host.view().extra.sharing);
    drop(guest);
    wait(|| std::net::TcpStream::connect(host_port).is_err()).await;
}
