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
        assert_eq!(
            compatible_surface(mode, Some("p010"), Some(10)),
            mode != Provider::Motion
        );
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
    assert!(!compatible_surface(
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
