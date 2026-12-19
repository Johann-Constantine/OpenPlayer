use super::*;
use crate::{Status, effects::Effects};
use std::{path::Path, thread};

#[test]
fn sizing_uses_the_source_crop_and_fitted_axes() {
    let size = [640, 360];
    assert_eq!(enlargement(size, size, 0, [1280, 720]), Some(2000));
    assert_eq!(enlargement(size, size, 0, [1920, 720]), Some(2000));
    assert_eq!(enlargement(size, [480, 360], 90, [720, 960]), Some(2000));
    assert_eq!(enlargement(size, size, 0, [640, 480]), None);
    assert_eq!(enlargement(size, size, 0, [4096, 2160]), Some(4000));
    assert_eq!(
        enlargement([4096, 2160], [2048, 1080], 0, [8192, 4320]),
        Some(2000)
    );
    assert_eq!(enlargement(size, [0, 1], 90, [720, 1280]), None);
    let nvidia = Filter {
        provider: Provider::Nvidia,
        milli: 2000,
        ..Filter::OFF
    };
    assert_eq!(nvidia.standard().unwrap().size(size), nvidia.size(size));
    assert_eq!(nvidia.size(size), [1280, 720]);
    assert_eq!(
        nvidia.spec().unwrap(),
        "@openplayer-v4:d3d11vpp=scale=2.000:scaling-mode=nvidia"
    );
    assert!(
        nvidia
            .standard()
            .unwrap()
            .spec()
            .unwrap()
            .ends_with("=standard")
    );
}

#[test]
fn extension_status_is_device_specific_and_failure_wins() {
    assert!(!supports_vendor(Provider::Nvidia, None));
    assert!(!supports_vendor(Provider::Intel, Some(0x10de)));
    assert!(supports_vendor(Provider::Motion, Some(0x1002)));
    assert!(!Capabilities::read("frc_amf,minterpolate,d3d11vpp2").amf_frc);
    assert!(!Capabilities::read("minterpolate").minterpolate);
    assert!(!Capabilities::read("d3d11vpp2").d3d11vpp);
    let mut s = Session::default();
    s.message(b"vo/gpu-next/d3d11", "LUID: 80000001000003f2");
    assert_eq!(s.luid, Some(0x80000001000003f2));
    s.active = Filter {
        provider: Provider::Intel,
        milli: 2000,
        ..Filter::OFF
    };
    s.trace_until = Some(Instant::now() + TRACE);
    s.message(b"d3d11vpp", "NVIDIA RTX Super Resolution enabled.");
    s.message(b"vf", "Intel Video Super Resolution enabled.");
    assert!(!s.accepted);
    s.message(b"d3d11vpp", "Intel Video Super Resolution enabled.");
    assert!(s.accepted);
    s.message(
        b"d3d11vpp",
        "Failed to enable Intel Video Super Resolution: E_FAIL",
    );
    assert!(s.failure.is_some());
    s.failure = None;
    s.message(
        b"vf",
        "Disabling filter openplayer-v4 because it has failed.",
    );
    assert!(s.failure.is_some());
    assert!(!owns("@openplayer-v42:lavfi=..."));
}

#[test]
fn hdr_requires_both_tags_and_no_creative_stack() {
    let mut e = Evidence {
        transfer: Some("pq".into()),
        ..Evidence::default()
    };
    assert!(!e.pq());
    e.primaries = Some("bt.2020".into());
    assert!(e.pq());
    assert!(
        Effects {
            provider: Provider::Hdr,
            deband: 10,
            ..Effects::ORIGINAL
        }
        .validate()
        .is_err()
    );
    assert!(
        Effects {
            provider: Provider::Intel,
            upscale: crate::effects::Upscale::Small,
            ..Effects::ORIGINAL
        }
        .validate()
        .is_err()
    );
}

#[test]
fn stacking_and_precision() {
    for mode in [
        Provider::Nvidia,
        Provider::Intel,
        Provider::Standard,
        Provider::Motion,
    ] {
        assert!(
            Effects {
                provider: mode,
                smart: Some(Default::default()),
                deband: 10,
                ..Effects::ORIGINAL
            }
            .validate()
            .is_ok()
        );
        assert!(compatible_surface(mode, Some("nv12"), Some(8)));
        assert!(!compatible_surface(mode, Some("p010"), Some(8)));
        assert!(!compatible_surface(mode, Some("p016"), Some(16)));
        assert!(compatible_surface(mode, Some("p010"), Some(10)));
    }
    let sr = Filter {
        provider: Provider::Nvidia,
        milli: 1500,
        p010: true,
        ..Filter::OFF
    };
    assert!(sr.spec().unwrap().ends_with("nvidia:format=p010"));
    assert!(
        sr.standard()
            .unwrap()
            .spec()
            .unwrap()
            .ends_with("standard:format=p010")
    );
    let mut s = Session::default();
    s.message(b"vo/gpu-next/libplacebo", "Device ID: 10de:2520 (rev a1)");
    assert_eq!(s.pci, Some((0x10de, 0x2520)));
    s.message(b"vo/gpu-next/libplacebo", "LUID:  0000000000000123");
    assert_eq!(s.luid, Some(0x123));
    s.message(b"vo/gpu-next/d3d11", "LUID: corrupt");
    assert_eq!((s.luid, s.pci), (None, None));
}

#[test]
#[ignore = "requires libmpv with minterpolate and a small 24 fps 8-bit SDR fixture with audio"]
fn live_motion() {
    let library = std::env::var_os("OPENPLAYER_MPV_DLL").unwrap();
    let clip = std::env::var_os("OPENPLAYER_TEST_MEDIA").unwrap();
    let mut p =
        Player::initialize(Path::new(&library), &[(c"vo", "null"), (c"ao", "null")]).unwrap();
    if let Some(dir) = std::env::var_os("OPENPLAYER_HD_FIXTURES") {
        hd_motion(&mut p, Path::new(&dir));
    }
    let caps = p.filters.caps;
    eprintln!(
        "d3d11vpp={} amf_frc={} minterpolate={}",
        caps.d3d11vpp, caps.amf_frc, caps.minterpolate
    );
    assert!(caps.minterpolate);
    let next = Filter {
        provider: Provider::Motion,
        rate: Some(Rate(48, 1)),
        cpu: true,
        ..Filter::OFF
    };
    p.configure(Presentation::SAFE).unwrap();
    p.open(Path::new(&clip)).unwrap();
    let wait = |p: &mut Player, t: f64| {
        let start = Instant::now();
        loop {
            let state = p.snapshot();
            assert_eq!(state.volume, 75.);
            assert_eq!(p.audio_events.writes, 0);
            assert!(
                state.status != Status::Error && start.elapsed() < Duration::from_secs(5),
                "{state:?}"
            );
            if state.position >= t && !state.details.seeking {
                break state;
            }
            thread::sleep(Duration::from_millis(20));
        }
    };
    let start = wait(&mut p, 0.4);
    assert_eq!(start.details.fps, Some(24.));
    if std::env::var_os("OPENPLAYER_TEST_MV").is_some() {
        assert!(caps.vapoursynth);
        let source = p.decoded_size().unwrap();
        p.apply_filter(Filter {
            script: Some(Rate(24, 1)),
            working: Some(source),
            source,
            threshold: 10,
            mvtools: true,
            ..next
        })
        .unwrap();
        wait(&mut p, 3.5);
        let fps = p.number(c"estimated-vf-fps").unwrap();
        eprintln!(
            "VS4 MVTools {fps} fps, {:?}, {:?}",
            p.string(c"vf"),
            p.snapshot().warnings
        );
        assert!((fps - 48.).abs() < 0.5);
        p.apply_filter(Filter::OFF).unwrap();
        return;
    }
    p.command(&["vf", "add", "@keep:format=fmt=yuv420p"])
        .unwrap();
    assert!(p.apply_filter(next).is_err());
    assert!(p.string(c"vf").unwrap().starts_with("@keep:"));
    p.command(&["vf", "remove", "@keep"]).unwrap();
    p.apply_filter(next).unwrap();
    // mpv averages the last 100 frames, including pre-switch frames.
    let active = wait(&mut p, 3.0);
    let fps = p.number(c"estimated-vf-fps").unwrap();
    let sync = p.number(c"avsync").unwrap();
    eprintln!(
        "live post-filter {fps} fps, avsync {sync} s, duration {:?}",
        active.duration
    );
    assert!((fps - 48.).abs() < 0.5 && sync.abs() < 0.1);
    assert_eq!(start.duration, active.duration);
    assert_eq!(start.details.speed, active.details.speed);
    assert_eq!(start.volume, active.volume);
    p.toggle_pause().unwrap();
    let position = p.snapshot().position;
    p.apply_filter(next).unwrap();
    assert_eq!(p.snapshot().position, position);
    p.seek(2.5).unwrap();
    p.toggle_pause().unwrap();
    wait(&mut p, 3.);
    p.apply_filter(Filter::OFF).unwrap();
    assert!(!owns(&p.string(c"vf").unwrap()));
    wait(&mut p, 7.45);
    assert!((p.number(c"estimated-vf-fps").unwrap() - 24.).abs() < 0.5);
    p.apply_filter(next).unwrap();
    p.open(Path::new(&clip)).unwrap();
    assert!(!owns(&p.string(c"vf").unwrap()));
    wait(&mut p, 0.4);
    let rate = Rate(60000, 1001);
    p.apply_filter(Filter {
        rate: Some(rate),
        quality: true,
        threshold: 12,
        ..next
    })
    .unwrap();
    let custom = wait(&mut p, 3.);
    let measured = p.number(c"estimated-vf-fps").unwrap();
    let offset = p.number(c"avsync").unwrap();
    eprintln!("Fractional MCI {measured} fps and A/V offset {offset} s");
    assert!((measured - rate.hz()).abs() < 0.5 && offset.abs() < 0.1);
    assert_eq!(custom.duration, start.duration);
    // Replace a live high-quality graph with an explicit reduced working size.
    let source = p.decoded_size().unwrap();
    p.apply_filter(Filter {
        source,
        working: Some([160, 90]),
        ..next
    })
    .unwrap();
    // mpv's last 100 durations still include 59.94 fps until ~2.1s after the switch.
    wait(&mut p, 6.0);
    assert_eq!(p.filtered_size(), Some([160, 90]));
    assert!((p.number(c"estimated-vf-fps").unwrap() - 48.).abs() < 0.5);
    p.toggle_pause().unwrap();
    let serial = p.filters.started;
    p.apply_filter(Filter {
        source,
        working: Some([160, 90]),
        ..next
    })
    .unwrap();
    assert_eq!(serial, p.filters.started);
    p.apply_filter(Filter::OFF).unwrap();
    p.stop().unwrap();
}

#[test]
fn hdr_rejection_and_late_acceptance_do_not_enable_a_new_configuration() {
    let mut session = Session {
        active: Filter {
            provider: Provider::Hdr,
            ..Filter::OFF
        },
        trace_until: Some(Instant::now() - Duration::from_secs(1)),
        ..Session::default()
    };
    session.message(b"d3d11vpp", "NVIDIA RTX Video HDR enabled.");
    assert!(!session.accepted);
    session.message(b"d3d11vpp", "NVIDIA RTX Video HDR not supported.");
    assert!(session.failure.is_some());
    assert_eq!(
        session.active.spec().as_deref(),
        Some("@openplayer-v4:d3d11vpp=nvidia-true-hdr=yes")
    );
}

#[test]
fn combined_hdr_requires_both_driver_messages() {
    let mut s = Session {
        active: Filter {
            provider: Provider::NvidiaHdr,
            milli: 1500,
            ..Filter::OFF
        },
        trace_until: Some(Instant::now() + TRACE),
        ..Session::default()
    };
    assert!(
        s.active
            .spec()
            .unwrap()
            .ends_with("scale=1.500:scaling-mode=nvidia:nvidia-true-hdr=yes")
    );
    assert!(compatible_surface(
        s.active.provider,
        Some("p010"),
        Some(10)
    ));
    s.message(b"d3d11vpp", "NVIDIA RTX Video HDR enabled.");
    assert!(!s.accepted);
    s.message(b"d3d11vpp", "NVIDIA RTX Super Resolution enabled.");
    assert!(s.accepted);
    s.message(b"d3d11vpp", "Failed to enable NVIDIA RTX Video HDR");
    assert!(s.failure.is_some());
}

#[test]
fn requested_rtx_sizes_are_derived_from_fitted_video() {
    for (source, fit) in [
        ([854, 480], [1280, 720]),
        ([854, 480], [1920, 1080]),
        ([1280, 720], [1920, 1080]),
        ([1280, 720], [2560, 1440]),
        ([1920, 1080], [2560, 1440]),
        ([1920, 1080], [2560, 1600]),
        ([1920, 1080], [3840, 2160]),
    ] {
        let sr = Filter {
            provider: Provider::Nvidia,
            source,
            milli: enlargement(source, source, 0, fit).unwrap(),
            ..Filter::OFF
        };
        let size = sr.size(source);
        for i in 0..2 {
            assert!(size[i] > source[i] && size[i] <= fit[i] + 1 && size[i] % 2 == 0);
        }
        assert_eq!(sr.standard().unwrap().size(source), size);
    }
}

#[test]
fn bounded_recovery_preserves_requests_and_does_not_promote_on_pressure() {
    let mut r = Recovery::default();
    let opts = Processing {
        auto_rate: true,
        quality: true,
        multiple: 4,
        ..Default::default()
    };
    let filter = Filter {
        working: Some([480, 270]),
        quality: true,
        rate: Some(Rate(96, 1)),
        ..Filter::OFF
    };
    assert!(!r.smaller);
    assert!(r.step(filter, opts, 24.).is_some() && r.balanced);
    assert!(r.step(filter, opts, 24.).is_some() && r.rate);
    for _ in 0..20 {
        assert!(r.step(filter, opts, 24.).is_none());
    }
    assert!(opts.quality && opts.multiple == 4);
    r.rate = false;
    assert!(r.step(filter, Processing::default(), 24.).is_none());
}

#[test]
fn generated_graph_uses_one_download_and_scales_before_search() {
    let mut f = Filter {
        provider: Provider::Motion,
        cpu: true,
        download: true,
        nv12: true,
        source: [1920, 1080],
        working: Some([480, 270]),
        rate: Some(Rate(60000, 1001)),
        ..Default::default()
    };
    assert_eq!(
        f.spec().unwrap(),
        "@openplayer-v4:lavfi=[hwdownload,format=nv12,scale=480:270:flags=fast_bilinear,format=yuv420p,minterpolate=fps=60000/1001:mi_mode=mci:scd=fdiff:scd_threshold=10:me=hexbs:mc_mode=obmc]"
    );
    f.quality = true;
    f.threshold = 17;
    f.download = false;
    f.nv12 = false;
    f.working = Some(f.source);
    let spec = f.spec().unwrap();
    assert!(!spec.contains("scale=") && !spec.contains("download"));
    assert!(spec.contains("threshold=17:me=epzs:mc_mode=aobmc:vsbmc=1"));
}

#[test]
fn external_failure_is_scoped_to_the_installed_engine() {
    let mut s = Session::default();
    s.message(b"vapoursynth", "Could not open runtime");
    assert!(s.failure.is_none());
    for mvtools in [true, false] {
        s.failure = None;
        s.active = Filter {
            provider: Provider::Motion,
            script: Some(Rate(24, 1)),
            mvtools,
            ..Default::default()
        };
        s.message(b"vapoursynth", "Could not load script");
        assert!(
            s.failure
                .unwrap()
                .contains(if mvtools { "MVTools" } else { "RIFE" })
        );
    }
}

#[test]
fn hdr_never_forces_p010_output_and_amf_search_is_explicit() {
    let f = Filter {
        provider: Provider::NvidiaHdr,
        p010: true,
        milli: 2000,
        ..Default::default()
    };
    let hdr = f.spec().unwrap();
    assert!(hdr.contains("true-hdr=yes") && !hdr.contains("format=p010"));
    let mut amf = Filter {
        provider: Provider::Motion,
        ..Filter::OFF
    };
    assert!(amf.spec().unwrap().contains("mv-search=performance"));
    amf.quality = true;
    assert!(amf.spec().unwrap().contains("mv-search=native"));
}

#[test]
fn changing_target_reuses_only_matching_motion_input_timing() {
    let current = Filter {
        provider: Provider::Motion,
        source: [640, 360],
        input_rate: Some(Rate(24, 1)),
        rate: Some(Rate(60000, 1001)),
        cpu: true,
        ..Filter::OFF
    };
    let mut next = Filter {
        rate: Some(Rate(48, 1)),
        working: Some([480, 270]),
        ..current
    };
    assert!(!Filter::OFF.same_motion_input(next));
    assert!(current.same_motion_input(next));
    next.input_rate = Some(Rate(25, 1));
    assert!(!current.same_motion_input(next));
    next.input_rate = current.input_rate;
    next.download = true;
    assert!(!current.same_motion_input(next));
    next.download = false;
    next.source = [1280, 720];
    assert!(!current.same_motion_input(next));
}

#[test]
fn p010_motion_keeps_one_download_and_converts_after_resize() {
    let f = Filter {
        provider: Provider::Motion,
        rate: Some(Rate(60, 1)),
        cpu: true,
        source: [1920, 1080],
        working: Some([430, 242]),
        download: true,
        p010: true,
        ..Filter::OFF
    };
    let graph = f.spec().unwrap();
    assert!(graph.contains(
        "hwdownload,format=p010le,scale=430:242:flags=fast_bilinear,format=yuv420p,minterpolate"
    ));
    assert_eq!(graph.matches("hwdownload").count(), 1);
}

#[test]
fn rejected_rate_change_restores_same_input_but_never_reenables_on_disable() {
    let mut config = crate::Configuration::default();
    let mut current = Presentation::SAFE;
    current.filter = Filter {
        provider: Provider::Motion,
        source: [1920, 1080],
        input_rate: Some(Rate(24, 1)),
        rate: Some(Rate(48, 1)),
        cpu: true,
        ..Filter::OFF
    };
    config.update(current, |_| Ok(())).unwrap().unwrap();
    let mut candidate = current;
    candidate.filter.rate = Some(Rate(60, 1));
    let result = config.update(candidate, |p| {
        if p == candidate {
            Err("rejected".into())
        } else {
            Ok(())
        }
    });
    assert!(result.unwrap().is_err());
    assert_eq!(config.applied, Some(current));
    config
        .update(Presentation::SAFE, |p| {
            assert_eq!(p, Presentation::SAFE);
            Err("failed".into())
        })
        .unwrap()
        .unwrap_err();
    assert_eq!(config.applied, None);
}

/// Optional real decoder and filter run. The null VO measures timestamps and
/// wall time independently. It cannot measure the physical display cadence.
fn hd_motion(p: &mut Player, dir: &Path) {
    p.configure(Presentation::SAFE).unwrap();
    for cap in [270, 180] {
        for (h, fps, hz) in [
            (720, 24, 48),
            (720, 30, 60),
            (1080, 24, 48),
            (1080, 24, 60),
            (1080, 30, 60),
        ] {
            let source = [h * 16 / 9, h];
            let working = Processing {
                height: cap,
                ..Default::default()
            }
            .dimensions(source, false);
            let start = Instant::now();
            p.open(&dir.join(format!("{h}-{fps}.mp4"))).unwrap();
            let mut admitted = false;
            let mut warm = None;
            loop {
                let s = p.snapshot();
                assert!(
                    s.status != Status::Error && start.elapsed() < Duration::from_secs(12),
                    "{s:?}"
                );
                if s.position >= 1.25 && warm.is_none() {
                    warm = s.details.dropped;
                }
                if !admitted && s.position > 0.15 && s.status == Status::Ready {
                    assert_eq!(p.decoded_size(), Some(source));
                    assert_eq!(s.details.fps, Some(f64::from(fps)));
                    p.apply_filter(Filter {
                        source,
                        working: Some(working),
                        cpu: true,
                        provider: Provider::Motion,
                        rate: Some(Rate(hz, 1)),
                        ..Filter::OFF
                    })
                    .unwrap();
                    admitted = true;
                } else if admitted && s.position >= 3.25 {
                    assert_eq!(p.filtered_size(), Some(working));
                    let measured = p.number(c"estimated-vf-fps").unwrap();
                    eprintln!(
                        "HD {h}p{fps} -> {hz} {working:?} filter {measured:.3} media {:.3}s wall {:.3}s drops {:?} after warmup {:?} sync {:?}",
                        s.position,
                        start.elapsed().as_secs_f64(),
                        s.details.dropped,
                        warm.zip(s.details.dropped)
                            .map(|(first, last)| last - first),
                        p.number(c"avsync")
                    );
                    assert!((measured - f64::from(hz)).abs() < 0.5);
                    break;
                }
                thread::sleep(Duration::from_millis(10));
            }
            p.apply_filter(Filter::OFF).unwrap();
            p.stop().unwrap();
        }
    }
}
