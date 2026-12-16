use super::effects::*;
// Shared opt-in smoke cases for the Win32 window and offscreen test desktop.
// Use tiny fixtures, one short selection at a time.
pub fn cases() -> Vec<(&'static str, Effects)> {
    let mut cases = vec![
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
