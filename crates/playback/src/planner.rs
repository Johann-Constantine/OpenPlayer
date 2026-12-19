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
    mci: bool,
}

pub(crate) fn external_enabled(engine: Engine) -> bool {
    if engine == Engine::Nvof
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
        mci: caps.minterpolate,
    };
    resolve(request.provider, target.decoder, o, platform, &input)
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
        return route;
    }
    if o.managed
        && i.display_available
        && !platform.battery
        && let (Some(hz), Some(fps)) = (platform.refresh, i.fps)
        && hz <= f64::from(o.maximum) + 0.1
        && hz > fps * i.speed + 0.1
        && (o.multiple != 1 || (hz - o.custom as f64 / 1000. * i.speed).abs() < 0.1)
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
    } else if o.managed && i.mci && o.engine == Engine::Auto && !i.amf {
        route.decoder = Decoder::Sw;
        route.explanation = "Requesting software decoding to avoid copying GPU frames. CPU Motion resizes the picture before interpolation.";
    } else if i.amf && o.engine == Engine::Auto {
        route.explanation =
            "Checking direct AMD 2× first. Other rates use CPU Motion when possible.";
    }
    route
}

#[cfg(test)]
mod tests {
    use super::*;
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
            mci: true,
            ..Default::default()
        };
        let pick = |o, i: &Input| resolve(Provider::Motion, Decoder::Auto, o, platform, i);
        assert!(pick(o, &i).display);
        o.multiple = 1;
        o.custom = 48000;
        assert_eq!(pick(o, &i).decoder, Decoder::Sw);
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
