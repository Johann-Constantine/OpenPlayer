use super::effects::*;
// Shared opt-in smoke cases for the Win32 window and offscreen test desktop.
// Use tiny fixtures, one short selection at a time.
pub fn cases() -> Vec<(&'static str, Effects)> {
    let mut cases = vec![
        (
            "smart",
            Effects {
                smart: Some(Smart::default()),
                ..Effects::ORIGINAL
            },
        ),
        (
            "smart-detail",
            Effects {
                smart: Some(Smart {
                    saturation: 0,
                    contrast: 0,
                    luminance: 0,
                    ..Smart::default()
                }),
                ..Effects::ORIGINAL
            },
        ),
        (
            "smart-color",
            Effects {
                smart: Some(Smart {
                    detail: 0,
                    ..Smart::default()
                }),
                ..Effects::ORIGINAL
            },
        ),
        (
            "smart-cinema",
            Effects {
                smart: Some(Smart::default()),
                scale: Scale::Lanczos,
                chroma: Chroma::Spline36,
                antiring: 30,
                ..Effects::ORIGINAL
            },
        ),
        (
            "smart-web",
            Effects {
                smart: Some(Smart::default()),
                deband: 32,
                denoise: true,
                scale: Scale::Sharp,
                ..Effects::ORIGINAL
            },
        ),
        (
            "native",
            Effects {
                deband: 42,
                scale: Scale::Lanczos,
                antiring: 25,
                dither: Dither::Ordered,
                ..Effects::ORIGINAL
            },
        ),
        (
            "sharpen",
            Effects {
                sharpen: 35,
                ..Effects::ORIGINAL
            },
        ),
        (
            "krig",
            Effects {
                chroma: Chroma::Krig,
                ..Effects::ORIGINAL
            },
        ),
        (
            "anime",
            Effects {
                upscale: Upscale::Small,
                ..Effects::ORIGINAL
            },
        ),
        (
            "fsrcnn",
            Effects {
                upscale: Upscale::Fsrcnn,
                ..Effects::ORIGINAL
            },
        ),
        (
            "denoise",
            Effects {
                denoise: true,
                ..Effects::ORIGINAL
            },
        ),
    ];
    if std::env::var_os("OPENPLAYER_TEST_AUDIT").is_some() {
        cases.push((
            "krig-fsrcnn",
            Effects {
                chroma: Chroma::Krig,
                upscale: Upscale::Fsrcnn,
                ..Effects::ORIGINAL
            },
        ));
        cases.push((
            "smart-sharpen",
            Effects {
                smart: Some(Smart::default()),
                sharpen: 20,
                ..Effects::ORIGINAL
            },
        ));
        macro_rules! uniform {
            ($($key:ident: $value:expr),* $(,)?) => {
                $(cases.push((
                    concat!("level-", stringify!($key)),
                    Effects {
                        smart: Some(Smart { $key: $value, ..Smart::default() }),
                        ..Effects::ORIGINAL
                    },
                ));)*
            };
        }
        uniform!(
            intensity: 20, detail: 90, threshold: 95, radius: 95,
            texture: 0, edges: 5, dark: 100, saturation: 95,
            contrast: 0, luminance: 30, shadows: 0, highlights: 0,
        );
    }
    if std::env::var_os("OPENPLAYER_TEST_PRESETS").is_some() {
        cases.extend([
            (
                "efficient",
                Effects {
                    upscale: Upscale::Small,
                    deband: 20,
                    ..Effects::ORIGINAL
                },
            ),
            (
                "cinema",
                Effects {
                    scale: Scale::Lanczos,
                    chroma: Chroma::Spline36,
                    antiring: 30,
                    ..Effects::ORIGINAL
                },
            ),
            (
                "web",
                Effects {
                    deband: 48,
                    denoise: true,
                    scale: Scale::Sharp,
                    ..Effects::ORIGINAL
                },
            ),
            (
                "fast-a",
                Effects {
                    upscale: Upscale::FastA,
                    ..Effects::ORIGINAL
                },
            ),
            (
                "fast-b",
                Effects {
                    upscale: Upscale::FastB,
                    deband: 32,
                    ..Effects::ORIGINAL
                },
            ),
            (
                "fast-c",
                Effects {
                    upscale: Upscale::FastC,
                    ..Effects::ORIGINAL
                },
            ),
        ])
    }
    cases
}
