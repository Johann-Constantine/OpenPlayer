use super::*;
use std::time::{Duration, Instant};

fn gpu(name: &str, integrated: Option<bool>) -> GraphicsAdapter {
    GraphicsAdapter {
        name: name.into(),
        software: integrated.is_none(),
        integrated,
        ..Default::default()
    }
}

fn machine(graphics: Vec<GraphicsAdapter>) -> Hardware {
    Hardware {
        graphics,
        ..Default::default()
    }
}

fn screen(width: u32, height: u32, hz: f64, hdr: bool) -> Display {
    Display {
        width,
        height,
        refresh_hz: Some(hz),
        hdr_active: Some(hdr),
        hdr_supported: Some(hdr),
        ..Default::default()
    }
}

const MOVIE: Media = Media {
    size: Some((1920, 1080)),
    codec: Some("hevc"),
    fps: Some(23.98),
    depth: Some(10),
    transfer: Some("bt.1886"),
    primaries: Some("bt.709"),
};
const HDR: Media = Media {
    transfer: Some("pq"),
    primaries: Some("bt.2020"),
    ..MOVIE
};

#[test]
fn owner_main10_sdr_hybrid_preserves_auto_safe() {
    let mut intel = gpu("Intel UHD Graphics", Some(true));
    intel.decode = Some(vec![DecodeSupport {
        profile: "HEVC Main 10",
        format: "P010",
        sizes: vec![[1920, 1080]],
    }]);
    let hardware = Hardware {
        cpu: "Intel Core i9-11900H".into(),
        graphics: vec![
            gpu("Microsoft Basic Render Driver", None),
            gpu("NVIDIA RTX 3060 Laptop GPU", Some(false)),
            intel,
        ],
        ..Default::default()
    };
    let display = Display {
        peak_nits: Some(270),
        refresh: Some([165040, 1000]),
        adapter_index: Some(2),
        ..screen(2560, 1600, 165.04, false)
    };
    let plan = hardware.plan(Some(&display), MOVIE, false, Output::Auto, false);
    assert_eq!(plan.profile, Profile::HighRefresh);
    assert_eq!(plan.scaler, "bicubic");
    assert!(!plan.software && !plan.hdr);
    assert_eq!(plan.peak, None);
    assert!(plan.decode_hint.starts_with("A driver"));
}

#[test]
fn physical_and_missing_probes_defer_unsupported_codecs_to_mpv() {
    let integrated = gpu("Intel", Some(true));
    let amd = gpu("AMD Radeon", Some(false));
    let nvidia = gpu("NVIDIA", Some(false));
    let basic = gpu("Microsoft Basic Render Driver", None);
    for adapters in [
        vec![],
        vec![integrated.clone()],
        vec![amd.clone()],
        vec![nvidia.clone()],
        vec![amd.clone(), nvidia.clone()],
        vec![integrated, nvidia],
        vec![basic.clone(), amd],
    ] {
        let source = Media {
            codec: Some("unsupported"),
            ..MOVIE
        };
        let plan = machine(adapters).plan(
            Some(&screen(1920, 1080, 60., false)),
            source,
            false,
            Output::Auto,
            false,
        );
        assert_eq!(plan.profile, Profile::Balanced);
        assert!(!plan.software);
        assert!(plan.decode_hint.contains("mpv"));
    }
    let plan = machine(vec![basic]).plan(None, MOVIE, false, Output::Auto, false);
    assert_eq!(plan.profile, Profile::Compatibility);
    assert!(plan.software);
}

#[test]
fn high_resolution_and_refresh_are_orthogonal_to_hdr_and_power() {
    let system = machine(vec![gpu("AMD", Some(false))]);
    let mut tv = screen(3840, 2160, 60., true);
    tv.peak_nits = Some(900);
    tv.white_nits = Some(160);
    for hz in [24., 60., 120., 144.] {
        tv.refresh_hz = Some(hz);
        let p = system.plan(Some(&tv), HDR, false, Output::Auto, false);
        assert!(p.high_resolution && p.hdr && p.peak == Some(900));
        assert_eq!(p.high_refresh, hz >= 100.);
        assert_eq!(
            p.profile,
            if hz < 100. {
                Profile::HighResolution
            } else {
                Profile::HighRefresh
            }
        );
        assert_eq!(p.scaler, if hz < 100. { "spline36" } else { "bicubic" });
        assert_eq!(
            system
                .plan(Some(&tv), HDR, false, Output::Auto, true)
                .scaler,
            "bicubic"
        );
        for m in [
            Media {
                fps: Some(60.),
                ..HDR
            },
            Media {
                size: Some((3840, 2160)),
                ..HDR
            },
        ] {
            assert_eq!(
                system.plan(Some(&tv), m, false, Output::Auto, false).scaler,
                "bicubic"
            );
        }
    }
}

#[test]
fn changes_follow_video_and_windows_never_enable_system_hdr() {
    let system = Hardware::default();
    let mut d = screen(3840, 2160, 60., true);
    d.peak_nits = Some(850);
    let plan = |d: &Display, m| system.plan(Some(d), m, false, Output::Auto, false);
    assert!(!plan(&d, MOVIE).hdr);
    assert!(plan(&d, HDR).hdr);
    assert!(
        !plan(
            &d,
            Media {
                transfer: None,
                ..HDR
            }
        )
        .hdr
    );
    assert!(
        !plan(
            &d,
            Media {
                primaries: None,
                ..HDR
            }
        )
        .hdr
    );
    for state in [Some(false), None] {
        d.hdr_active = state;
        assert!(!plan(&d, MOVIE).hdr);
        assert!(!plan(&d, HDR).hdr);
        assert!(!system.plan(Some(&d), HDR, false, Output::Hdr, false).hdr);
    }
    d.hdr_active = Some(true);
    d.mirrored = true;
    assert!(!plan(&d, HDR).hdr);
    d.mirrored = false;
    assert!(plan(&d, HDR).hdr);
}

#[test]
fn invalid_metadata_is_not_a_calibration() {
    let mut d = screen(0, 0, f64::NAN, true);
    d.white_nits = Some(200);
    for peak in [None, Some(0), Some(150), Some(10001)] {
        d.peak_nits = peak;
        let p = Hardware::default().plan(Some(&d), HDR, false, Output::Auto, false);
        assert_eq!(p.peak, None);
        assert!(!p.hdr);
        let manual = Hardware::default().plan(Some(&d), HDR, false, Output::Hdr, false);
        assert!(manual.hdr);
        assert_eq!(manual.peak, None);
        assert_eq!(p.profile, Profile::Balanced);
    }
    d.hdr_supported = Some(false);
    assert!(
        !Hardware::default()
            .plan(Some(&d), HDR, false, Output::Auto, false)
            .hdr
    );
}

#[test]
fn manual_compatibility_and_sdr_can_return_to_automatic() {
    let d = Display {
        peak_nits: Some(850),
        ..screen(3840, 2160, 60., true)
    };
    let system = machine(vec![gpu("AMD", Some(false))]);
    let plan = |sw, mode| system.plan(Some(&d), HDR, sw, mode, false);
    assert!(!plan(false, Output::Sdr).hdr);
    assert_eq!(plan(true, Output::Hdr).profile, Profile::Compatibility);
    assert!(!plan(true, Output::Hdr).hdr);
    assert!(plan(false, Output::Auto).hdr);
}

fn dual() -> [Display; 2] {
    [
        Display {
            name: "Identical".into(),
            monitor: 1,
            key: Some("one".into()),
            dpi: Some(144),
            bounds: Rect(-1920, 0, 0, 1080),
            ..Default::default()
        },
        Display {
            name: "Identical".into(),
            monitor: 2,
            key: Some("two".into()),
            dpi: Some(96),
            bounds: Rect(0, 0, 3840, 2160),
            ..Default::default()
        },
    ]
}

#[test]
fn identical_names_do_not_merge_and_duplicate_keys_or_clones_cannot_persist() {
    let mut displays = dual();
    protect_identities(&mut displays);
    assert_ne!(displays[0].key, displays[1].key);
    displays[1].key = displays[0].key.clone();
    protect_identities(&mut displays);
    assert!(displays.iter().all(|d| d.key.is_none()));
    let mut displays = dual();
    for d in &mut displays {
        d.mirrored = true;
    }
    protect_identities(&mut displays);
    assert!(displays.iter().all(|d| d.key.is_none()));
}

#[test]
fn mixed_dpi_drag_ties_disconnect_and_reconnect() {
    let mut target = Target::default();
    let displays = dual();
    let now = Instant::now();
    let window = |x| Rect(x, 30, x + 1000, 1030);
    let mut select = |screens: &[Display], x, t| {
        target.select(screens, Some(window(x)), now + Duration::from_millis(t))
    };
    assert_eq!(select(&displays, -850, 0), Some(0));
    for (t, x) in [
        (100, -495),
        (600, -480),
        (800, -200),
        (960, -900),
        (1200, -100),
        (1499, -100),
    ] {
        assert_eq!(select(&displays, x, t), Some(0));
    }
    assert_eq!(select(&displays, -100, 1500), Some(1));
    assert!(offscreen(&displays[..1], window(200)));
    assert_eq!(select(&displays[..1], 200, 1600), Some(0));
    assert!(!offscreen(&displays, window(200)));
    assert_eq!(select(&displays, 200, 1900), Some(0));
    assert_eq!(select(&displays, 200, 2200), Some(1));
    assert_eq!(
        target.select(&displays, None, now + Duration::from_secs(4)),
        Some(1)
    );
}

#[test]
fn active_internal_hdr_can_use_auto_peak_without_a_dxgi_luminance_reading() {
    let mut d = screen(2560, 1600, 165., true);
    d.adapter = Some("Intel".into());
    d.peak_nits = None;
    d.color_evidence(Some((51, 2)), None, None);
    let system = Hardware::default();
    let native = system.plan(Some(&d), HDR, false, Output::Auto, false);
    assert!(native.hdr && native.peak.is_none());
    assert!(!system.plan(Some(&d), MOVIE, false, Output::Auto, false).hdr);
    d.color_evidence(Some((57, 0)), None, None);
    assert!(!system.plan(Some(&d), HDR, false, Output::Auto, false).hdr);
}
