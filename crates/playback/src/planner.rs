//! Choose a complete route before mutating the player. The guard still checks
//! measured surface, transfer, geometry, memory and pass evidence at admission.
use crate::{
    Decoder, Player, Presentation,
    effects::{Effects, Provider},
    enhancement::Platform,
    motion::{Engine, Processing},
};

#[derive(Clone, Copy, Debug)]
pub(crate) struct Route {
    pub decoder: Decoder,
    pub display: bool,
    pub explanation: &'static str,
}

#[derive(Default)]
struct Input {
    fps: Option<f64>,
    speed: f64,
    hdr: bool,
    display_available: bool,
    external_ready: bool,
    amf: bool,
}

pub(crate) fn external_enabled(engine: Engine) -> bool {
    if std::env::var_os("OPENPLAYER_SAFE_MODE").is_some() {
        return false;
    }
    if engine == Engine::Nvof
        && (std::env::var_os("VSSCRIPT_PATH").is_some()
            || std::env::var("OPENPLAYER_ENABLE_MVTOOLS").as_deref() == Ok("1"))
        && std::env::var_os("LOCALAPPDATA").is_some_and(|v| {
            std::path::PathBuf::from(v)
                .join("OpenPlayer/components/flow-badc0de/enabled")
                .is_file()
        })
    {
        return true;
    }
    let key = match engine {
        Engine::Mvtools => "OPENPLAYER_ENABLE_MVTOOLS",
        Engine::Rife => "OPENPLAYER_ENABLE_RIFE",
        Engine::Nvof => "OPENPLAYER_ENABLE_NVOF",
        _ => return false,
    };
    std::env::var(key).as_deref() == Ok("1")
}

pub(crate) fn plan(
    p: &Player,
    target: &Presentation,
    request: Effects,
    o: Processing,
    platform: Platform,
    failed: bool,
) -> Route {
    let v = &p.state.details;
    let caps = p.filters.caps;
    let input = Input {
        fps: v.fps,
        speed: v.speed,
        hdr: target.hdr_output || matches!(v.transfer.as_deref(), Some("pq" | "hlg")),
        display_available: platform.hardware && !failed && p.display_capable(),
        external_ready: caps.vapoursynth
            && external_enabled(o.engine)
            && (o.engine != Engine::Nvof || platform.nvidia_installed),
        amf: caps.amf_frc && platform.vendor == Some(0x1002),
    };
    let mut route = resolve(request.provider, target.decoder, o, platform, &input);
    if route.decoder == Decoder::D3d11va && target.decoder == Decoder::Auto {
        let enlarged = p
            .decoded_size()
            .zip(p.geometry())
            .is_some_and(|(source, [_, _, w, h])| {
                crate::analysis::ratios(
                    p.visible_size(source),
                    [w, h],
                    p.integer(c"video-params/rotate").unwrap_or(0),
                )
                .iter()
                .all(|n| *n > 1.)
            });
        if !caps.d3d11vpp
            || input.hdr
            || request.provider.hdr() && !platform.hdr_ready
            || request.provider != Provider::Hdr && !enlarged
        {
            route.decoder = target.decoder;
            route.explanation = "Keeping automatic decoding until processing requirements are met.";
        }
    }
    route
}

fn resolve(
    kind: Provider,
    decoder: Decoder,
    o: Processing,
    platform: Platform,
    i: &Input,
) -> Route {
    let mut route = Route {
        decoder,
        display: false,
        explanation: "",
    };
    if kind != Provider::Motion {
        if decoder == Decoder::Auto
            && matches!(
                kind,
                Provider::Nvidia | Provider::NvidiaHdr | Provider::Hdr | Provider::Intel
            )
            && crate::compatibility::supports_vendor(kind, platform.vendor)
        {
            route.decoder = Decoder::D3d11va;
            route.explanation = "Requesting direct D3D11VA on the matching renderer. Surface and driver acceptance are checked separately.";
        }
        return route;
    }
    if o.engine == Engine::Auto
        && i.display_available
        && !platform.battery
        && let (Some(hz), Some(fps)) = (platform.refresh, i.fps)
        && hz <= f64::from(o.maximum) + 0.1
        && hz > fps * i.speed + 0.1
        && let Ok(rate) = o.target(fps, platform.refresh, i.speed)
        && (hz - rate.hz() * i.speed).abs()
            <= if o.managed && o.multiple != 1 {
                rate.hz() * i.speed * 0.26
            } else {
                0.1
            }
    {
        route.display = true;
        route.explanation =
            "Requesting display-rate GPU Motion. Original frames keep their resolution.";
        return route;
    }
    if i.hdr {
        route.explanation = "Keeping HDR mapping. Fixed-rate Motion requires SDR. Try GPU Motion on a compatible display.";
        return route;
    }
    if decoder == Decoder::Auto && i.external_ready {
        route.decoder = Decoder::Sw;
        route.explanation = "Requesting software decoding for the selected external Motion engine.";
    } else if o.engine == Engine::Auto {
        route.explanation = if i.amf {
            "Checking direct AMD AMF 2×. CPU interpolation requires manual selection."
        } else if platform.battery {
            "Automatic GPU display interpolation paused on battery."
        } else if i.display_available {
            "Display cadence exceeds the automatic workload or requested rate. Choose GPU Motion to explicitly match refresh."
        } else {
            "No qualified GPU display route. Check the GPU Motion playback update and selected renderer."
        };
    }
    route
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn direct_decode_requires_matching_renderer() {
        for (vendor, want) in [(0x8086, Decoder::Auto), (0x10de, Decoder::D3d11va)] {
            let platform = Platform {
                vendor: Some(vendor),
                ..Default::default()
            };
            for (input, expected) in [(Decoder::Auto, want), (Decoder::Sw, Decoder::Sw)] {
                assert_eq!(
                    resolve(
                        Provider::Nvidia,
                        input,
                        Processing::default(),
                        platform,
                        &Input::default()
                    )
                    .decoder,
                    expected
                );
            }
        }
    }
    #[test]
    fn auto_resolves_display_cpu_and_external_without_overwriting_preferences() {
        let mut o = Processing {
            managed: true,
            ..Default::default()
        };
        let platform = Platform {
            refresh: Some(60.),
            ..Default::default()
        };
        let mut i = Input {
            fps: Some(24.),
            speed: 1.,
            display_available: true,
            ..Default::default()
        };
        let pick = |o, i: &Input| resolve(Provider::Motion, Decoder::Auto, o, platform, i);
        assert!(pick(o, &i).display);
        o.multiple = 1;
        o.custom = 48000;
        assert!(!pick(o, &i).display);
        assert_eq!(pick(o, &i).decoder, Decoder::Auto);
        let high = Platform {
            refresh: Some(165.),
            ..platform
        };
        assert!(
            !resolve(
                Provider::Motion,
                Decoder::Auto,
                Processing {
                    maximum: 180,
                    multiple: 2,
                    ..o
                },
                high,
                &i
            )
            .display
        );
        assert!(
            !pick(
                Processing {
                    engine: Engine::Ffmpeg,
                    multiple: 2,
                    ..o
                },
                &i
            )
            .display
        );
        i.hdr = true;
        assert_eq!(pick(o, &i).decoder, Decoder::Auto);
        i.hdr = false;
        i.display_available = false;
        i.amf = true;
        assert_eq!(pick(o, &i).decoder, Decoder::Auto);
        o.managed = false;
        o.engine = Engine::Mvtools;
        assert_eq!(pick(o, &i).decoder, Decoder::Auto);
        i.external_ready = true;
        assert_eq!(pick(o, &i).decoder, Decoder::Sw);
        assert_eq!(
            resolve(Provider::Motion, Decoder::D3d11va, o, platform, &i).decoder,
            Decoder::D3d11va
        );
    }
}
