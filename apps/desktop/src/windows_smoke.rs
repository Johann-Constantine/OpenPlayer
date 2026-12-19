use openplayer_playback::effects;
mod cases {
    include!("../../../crates/playback/tests/common/cases.rs");
}
use openplayer_playback::{Player, Presentation, Status};
use std::{
    path::PathBuf,
    thread,
    time::{Duration, Instant},
};
use windows::{
    Win32::{
        Foundation::HWND,
        UI::WindowsAndMessaging::{
            CreateWindowExW, DestroyWindow, DispatchMessageW, GW_CHILD, GetWindow, MSG, PM_REMOVE,
            PeekMessageW, SWP_NOACTIVATE, SWP_NOZORDER, SendMessageW, SetWindowPos,
            TranslateMessage, WINDOW_EX_STYLE, WM_SETTINGCHANGE, WS_OVERLAPPEDWINDOW, WS_VISIBLE,
        },
    },
    core::w,
};

struct TestWindow(HWND);

impl Drop for TestWindow {
    fn drop(&mut self) {
        let _ = unsafe { DestroyWindow(self.0) };
    }
}

#[test]
#[ignore = "requires a Windows desktop, D3D11, libmpv, and a local video fixture"]
fn d3d11_video_embeds_in_win32_window() {
    let library = PathBuf::from(std::env::var_os("OPENPLAYER_MPV_DLL").expect("libmpv DLL path"));
    let clip = PathBuf::from(std::env::var_os("OPENPLAYER_TEST_MEDIA").expect("test video path"));
    let window = TestWindow(
        unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE(0),
                w!("STATIC"),
                w!("OpenPlayer D3D11 smoke test"),
                WS_OVERLAPPEDWINDOW | WS_VISIBLE,
                0,
                0,
                640,
                360,
                None,
                None,
                None,
                None,
            )
        }
        .expect("create a Win32 playback parent"),
    );
    let parent = window.0.0 as isize;
    let start = Instant::now();
    let hardware = openplayer_hardware::windows::scan(None);
    assert!(!hardware.cpu.is_empty() && hardware.logical_cores > 0);
    let mut scanner = openplayer_hardware::windows::DisplayScanner::default();
    let displays = scanner.scan(&hardware, true);
    eprintln!(
        "Initial inventory and topology {:?}, {} adapters, {} outputs",
        start.elapsed(),
        hardware.graphics.len(),
        displays.len()
    );
    let start = Instant::now();
    for _ in 0..10 {
        let _ = scanner.scan(&hardware, false);
    }
    eprintln!("Mean topology scan {:?}", start.elapsed() / 10);
    let active = openplayer_hardware::Target::default()
        .select(
            &displays,
            openplayer_hardware::windows::window_rect(parent),
            Instant::now(),
        )
        .unwrap();
    let display = displays
        .get(active)
        .expect("find the monitor containing the Win32 window");
    assert!(display.width > 0 && display.height > 0);
    // Exercise the actual subclass and worker on this temporary window.
    let worker = crate::discovery::Discovery::start(window.0).unwrap();
    let wait_for_report = || {
        let deadline = Instant::now() + Duration::from_secs(6);
        loop {
            pump();
            if let Some(report) = worker.take() {
                return report;
            }
            assert!(Instant::now() < deadline, "no discovery update");
            thread::sleep(Duration::from_millis(10));
        }
    };
    let first = wait_for_report();
    assert!(!first.displays.is_empty());
    for _ in 0..10 {
        unsafe {
            SendMessageW(window.0, WM_SETTINGCHANGE, None, None);
        }
    }
    let second = wait_for_report();
    assert!(second.metrics.count > first.metrics.count);
    assert!(!second.displays.is_empty());
    let right = displays.iter().map(|d| d.bounds.2).max().unwrap() + 128;
    unsafe {
        SetWindowPos(
            window.0,
            None,
            right,
            0,
            640,
            360,
            SWP_NOZORDER | SWP_NOACTIVATE,
        )
    }
    .unwrap();
    crate::discovery::recover(parent, false);
    pump();
    let rect = openplayer_hardware::windows::window_rect(parent).unwrap();
    assert!(!openplayer_hardware::offscreen(&displays, rect));
    if std::env::var_os("OPENPLAYER_TEST_MOTION").is_some() {
        unsafe {
            SetWindowPos(
                window.0,
                None,
                0,
                0,
                352,
                220,
                SWP_NOZORDER | SWP_NOACTIVATE,
            )
        }
        .unwrap();
        pump();
    }
    let playback = thread::spawn(move || {
        let manual = std::env::var_os("OPENPLAYER_TEST_ADAPTER").is_some();
        let preferred = manual.then(|| hardware.graphics.iter().find(|a| a.local()).unwrap());
        let name = preferred.and_then(|a| hardware.resolve_gpu(&a.key(), None).unwrap());
        let mut player =
            Player::on_gpu(&library, parent, name).expect("initialize the D3D11 player");
        let mut target = Presentation {
            decoder: openplayer_playback::Decoder::Auto,
            scaler: "bicubic",
            display_motion: None,
            hdr_output: false,
            effects: Default::default(),
            filter: Default::default(),
            tone: Default::default(),
            peak_nits: None,
        };
        let start = Instant::now();
        player
            .configure(target)
            .expect("apply the automatic decoder");
        eprintln!("Initial settings {:?}", start.elapsed());
        let mut switched_at = None;
        // Use a video-only fixture so the smoke test is independent of the audio device.
        player.open(&clip).expect("open the test video");
        let deadline = Instant::now() + Duration::from_secs(15);
        loop {
            let playback = player.snapshot();
            if playback.status == Status::Ready && playback.has_video && playback.position > 0.25 {
                if switched_at.is_none() {
                    eprintln!(
                        "Automatic playback · decoder {:?}, known {}",
                        playback.decoder, playback.decoder_known
                    );
                    if let Some(a) = preferred {
                        assert_eq!(player.renderer_luid(), Some(a.id()));
                        assert_eq!(player.renderer_pci(), Some((a.vendor_id, a.device_id)));
                        assert!(
                            hardware
                                .renderer(player.renderer_luid(), player.renderer_pci())
                                .is_some()
                        );
                        eprintln!("Explicit adapter matched on LUID and PCI IDs");
                    }
                    target.decoder = openplayer_playback::Decoder::Sw;
                    player
                        .configure(target)
                        .expect("switch to software while playing");
                    switched_at = Some(playback.position);
                }
                if playback.position > switched_at.unwrap() + 0.1
                    && playback.decoder_known
                    && playback.decoder.is_none()
                {
                    player.toggle_pause().unwrap();
                    let paused = player.snapshot();
                    assert!(paused.paused);
                    let now = Instant::now();
                    target.scaler = "spline36";
                    player.configure(target).unwrap();
                    eprintln!("Paused scaler switch {:?}", now.elapsed());
                    let after = player.snapshot();
                    assert_eq!(after.generation, paused.generation);
                    assert!(after.paused && (after.position - paused.position).abs() < 0.1);
                    assert_eq!(after.volume, paused.volume);
                    let child = unsafe { GetWindow(HWND(parent as *mut _), GW_CHILD) }
                        .expect("libmpv should create a child window");
                    assert!(!child.0.is_null());
                    let png = std::env::temp_dir()
                        .join(format!("OpenPlayer-é-{}.png", std::process::id()));
                    player.screenshot(&png).expect("capture a video frame");
                    let image = std::fs::read(&png).expect("read the screenshot");
                    std::fs::remove_file(png).unwrap();
                    assert!(image.starts_with(b"\x89PNG\r\n\x1a\n"));
                    if let Some(dir) = std::env::var_os("OPENPLAYER_TEST_EFFECTS") {
                        use openplayer_playback::effects::*;
                        use openplayer_playback::enhancement::{Guard, Platform};
                        let mut guard = Guard::default();
                        guard
                            .request(
                                player.generation(),
                                Effects {
                                    deband: 30,
                                    ..Effects::ORIGINAL
                                },
                                false,
                                false,
                            )
                            .unwrap();
                        let probe = guard.plan(
                            &mut player,
                            &mut target,
                            Platform {
                                hardware: true,
                                ..Platform::default()
                            },
                        );
                        eprintln!(
                            "D3D11 admission {} {} {:?}",
                            probe.status, probe.reason, probe.output
                        );
                        assert_eq!(target.effects.deband, 30);
                        for (name, effects) in cases::cases() {
                            let start = Instant::now();
                            if std::env::var("OPENPLAYER_TEST_EFFECT").is_ok_and(|one| one != name)
                            {
                                continue;
                            }
                            if effects.sharpen > 0 && !adaptive_supported() {
                                assert!(
                                    player
                                        .configure(Presentation { effects, ..target })
                                        .is_err()
                                );
                                eprintln!("Blocked unsupported adaptive sharpen");
                                continue;
                            }
                            eprintln!("applying {name}");
                            target.effects = effects;
                            player.configure(target).unwrap();
                            if std::env::var_os("OPENPLAYER_TEST_PASSES").is_some() {
                                player.toggle_pause().unwrap();
                                // Short, sparse VO timing samples. A reported zero means
                                // no complete sample, never a zero-cost renderer.
                                thread::sleep(Duration::from_millis(300));
                                let mut times = Vec::new();
                                for _ in 0..10 {
                                    thread::sleep(Duration::from_millis(65));
                                    if let Some((Some(ms), _)) = player.render_sample(false) {
                                        times.push(ms)
                                    }
                                }
                                if !times.is_empty() {
                                    times.sort_by(f64::total_cmp);
                                    eprintln!(
                                        "{name} n={} p50/p95/p99 ms {:?}",
                                        times.len(),
                                        [50, 95, 99]
                                            .map(|q| times[(times.len() * q).div_ceil(100) - 1])
                                    );
                                }
                                player.toggle_pause().unwrap();
                                let sample = player.render_sample(false).unwrap();
                                eprintln!("{name} fresh passes {sample:?}");
                                for shader in effects.shaders() {
                                    if shader.marker == "AutoDownscale" {
                                        continue;
                                    }
                                    assert!(
                                        sample.1.iter().any(|pass| pass.contains(shader.marker)),
                                        "missing {}",
                                        shader.marker
                                    );
                                }
                                continue;
                            }
                            let pair = player.compare(target);
                            thread::sleep(Duration::from_millis(120));
                            eprintln!(
                                "{name} {:?} {:?} {:?}",
                                start.elapsed(),
                                player.render_sample(true),
                                player.snapshot().warnings
                            );
                            let (a, b) = pair.unwrap();
                            assert_ne!(a, b, "{name} unchanged");
                            for (key, data) in [("original", a), ("enhanced", b)] {
                                std::fs::write(
                                    PathBuf::from(&dir).join(format!("{name}-{key}.png")),
                                    data,
                                )
                                .unwrap();
                            }
                        }
                        target.effects = Effects::ORIGINAL;
                        player.configure(target).unwrap();
                    }
                    if std::env::var_os("OPENPLAYER_TEST_MOTION").is_some() {
                        motion(&mut player, target);
                    }
                    player.stop().unwrap();
                    return;
                }
            }
            assert_ne!(playback.status, Status::Error, "{playback:?}");
            assert!(Instant::now() < deadline, "{playback:?}");
            thread::sleep(Duration::from_millis(10));
        }
    });

    // Like the Tauri UI thread, the owner must service Win32 window messages
    // while other threads make synchronous libmpv calls.
    let deadline = Instant::now() + Duration::from_secs(100);
    while !playback.is_finished() {
        pump();
        assert!(Instant::now() < deadline, "D3D11 playback did not finish");
        thread::sleep(Duration::from_millis(10));
    }
    playback.join().expect("D3D11 playback smoke test");
}

fn pump() {
    let mut message = MSG::default();
    while unsafe { PeekMessageW(&mut message, None, 0, 0, PM_REMOVE) }.as_bool() {
        let _ = unsafe { TranslateMessage(&message) };
        unsafe { DispatchMessageW(&message) };
    }
}

/// Exercise actual admission, presentation and hold-to-bypass with a small
/// progressive 24 Hz fixture. No accelerated adapter is simulated here.
fn motion(player: &mut Player, base: Presentation) {
    use openplayer_playback::{
        Configuration,
        effects::{Effects, Provider},
        enhancement::{Guard, Platform},
    };
    let mut guard = Guard::default();
    use openplayer_playback::motion::{Engine, Processing};
    guard
        .processing(Processing {
            engine: Engine::Ffmpeg,
            ..Default::default()
        })
        .unwrap();
    let mut config = Configuration::default();
    let effects = Effects {
        provider: Provider::Motion,
        deband: 20,
        ..Effects::ORIGINAL
    };
    let platform = Platform {
        refresh: Some(60.),
        hardware: true,
        ..Default::default()
    };
    let start = Instant::now();
    // The short run asserts B removes live motion. The sustained run also
    // permits a measured deadline rollback on a slow software D3D11 device.
    let sustained = std::env::var("OPENPLAYER_TEST_MOTION").as_deref() == Ok("sustained");
    let mut since = None;
    let mut last = "";
    player.toggle_pause().unwrap();
    loop {
        let state = player.snapshot();
        let bypass = since.is_some_and(|t: Instant| {
            t.elapsed()
                > if sustained {
                    Duration::from_secs(4)
                } else {
                    Duration::from_millis(400)
                }
        });
        guard
            .request(state.generation, effects, bypass, false)
            .unwrap();
        let mut target = base;
        let report = guard.plan(player, &mut target, platform);
        if report.reason != last {
            eprintln!("Motion {} {}", report.status, report.reason);
            last = report.reason;
        }
        if let Some(result) = config.reconcile(target, player) {
            result.unwrap();
        }
        if bypass {
            assert_eq!(config.applied, Some(base));
            break;
        }
        assert!(start.elapsed() < Duration::from_secs(7), "{state:?}");
        if target.filter.provider() == Provider::Motion {
            assert_eq!(target.effects.deband, 20);
            since.get_or_insert_with(Instant::now);
        } else if since.is_some() {
            assert!(
                sustained
                    && report.status == "Automatically disabled"
                    && (report.reason.starts_with("Measured renderer time")
                        || report.reason.starts_with("Repeated frame drops")
                        || report
                            .reason
                            .starts_with("Processing missed playback deadlines")),
                "unexpected removal {}",
                report.reason
            );
            assert_eq!(
                config.applied,
                Some(Presentation {
                    effects: Effects {
                        deband: 20,
                        ..Effects::ORIGINAL
                    },
                    ..base
                })
            );
            for _ in 0..3 {
                thread::sleep(Duration::from_millis(150));
                player.snapshot();
                let mut target = base;
                let latched = guard.plan(player, &mut target, platform);
                assert_eq!(latched.status, "Automatically disabled");
                assert_eq!(target.effects.deband, 20);
                assert!(config.reconcile(target, player).is_none());
            }
            break;
        }
        thread::sleep(Duration::from_millis(130));
    }
}
