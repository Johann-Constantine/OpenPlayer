//! Coordinate a small set of renderer options. libmpv has no atomic option
//! batch, so verify readbacks and compensate within the same exclusive call.
use super::{Decoder, Error, Filter, Player};
use std::{
    ffi::CStr,
    time::{Duration, Instant},
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Tone {
    #[default]
    Auto,
    #[serde(rename = "bt.2390")]
    Bt2390,
    Spline,
    Hable,
    Reinhard,
}
impl Tone {
    fn option(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Bt2390 => "bt.2390",
            Self::Spline => "spline",
            Self::Hable => "hable",
            Self::Reinhard => "reinhard",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Presentation {
    pub decoder: Decoder,
    pub display_motion: Option<crate::display_motion::DisplayMotion>,
    pub filter: Filter,
    pub effects: super::effects::Effects,
    pub scaler: &'static str,
    pub hdr_output: bool,
    pub tone: Tone,
    pub peak_nits: Option<u32>,
}

impl Presentation {
    pub const SAFE: Self = Self {
        decoder: Decoder::Sw,
        display_motion: None,
        filter: Filter::OFF,
        effects: super::effects::Effects::ORIGINAL,
        scaler: "bilinear",
        hdr_output: false,
        tone: Tone::Auto,
        peak_nits: None,
    };
}

#[derive(Default)]
pub struct Configuration {
    attempted: Option<Presentation>,
    pub applied: Option<Presentation>,
    check_at: Option<Instant>,
    mismatch: bool,
    generation: u64,
}

impl Configuration {
    pub fn retry(&mut self) {
        self.attempted = None;
    }

    /// Check delayed renderer negotiation separately from option readback.
    /// A missing or linear (potentially scRGB) target is inconclusive. Only
    /// two consecutive explicit SDR readings while playing trigger recovery.
    pub fn reconcile(
        &mut self,
        request: Presentation,
        player: &mut Player,
    ) -> Option<Result<(), String>> {
        let now = Instant::now();
        if self.generation != player.generation() {
            self.generation = player.generation();
            self.retry();
        }
        if std::mem::take(&mut player.device_lost)
            && self.applied != Some(Presentation::SAFE)
            && self.applied.is_some()
        {
            return self.recover(
                request,
                Presentation::SAFE,
                "Video device lost or output initialization failed",
                player,
            );
        }
        if let Some(result) =
            self.update(request, |p| player.configure(p).map_err(|e| e.to_string()))
        {
            self.check_at = Some(now + Duration::from_secs(1));
            self.mismatch = false;
            return Some(result);
        }
        if !request.hdr_output
            || self.applied != Some(request)
            || !player.state.has_video
            || player.state.paused
            || self.check_at.is_none_or(|at| now < at)
        {
            return None;
        }
        self.check_at = Some(now + Duration::from_secs(1));
        if self.repeated_sdr(player.string(c"video-target-params/gamma").as_deref()) {
            player.filters.fail("The renderer continued to report SDR.");
            let sdr = Presentation {
                filter: Filter::OFF,
                hdr_output: false,
                peak_nits: None,
                ..request
            };
            return self.recover(
                request,
                sdr,
                "The renderer continued to report SDR after the HDR request",
                player,
            );
        }
        None
    }

    fn repeated_sdr(&mut self, transfer: Option<&str>) -> bool {
        let sdr = matches!(transfer, Some("srgb" | "bt.1886" | "gamma2.2" | "gamma2.4"));
        std::mem::replace(&mut self.mismatch, sdr) && sdr
    }

    fn recover(
        &mut self,
        request: Presentation,
        fallback: Presentation,
        reason: &str,
        player: &mut Player,
    ) -> Option<Result<(), String>> {
        // The current configuration failed after the synchronous writes.
        // Do not restore it, and keep the original request latched.
        self.applied = None;
        self.retry();
        let result = self.update(fallback, |p| player.configure(p).map_err(|e| e.to_string()))?;
        self.attempted = Some(request);
        let detail = match result {
            Ok(()) if fallback == Presentation::SAFE => {
                "Using software compatibility settings. Reopen the file if playback stopped."
                    .to_owned()
            }
            Ok(()) => "Using SDR.".to_owned(),
            Err(e) => format!("Recovery failed. {e}"),
        };
        Some(Err(format!("{reason}. {detail}")))
    }

    /// No more than one rollback and one compatibility attempt per request.
    pub fn update(
        &mut self,
        request: Presentation,
        mut apply: impl FnMut(Presentation) -> Result<(), String>,
    ) -> Option<Result<(), String>> {
        if self.attempted.replace(request) == Some(request) {
            return None;
        }
        if let Err(reason) = apply(request) {
            // Never restore PQ on a display that just lost HDR, or re-enable
            // acceleration after an explicit switch to software.
            let mut error = reason;
            if let Some(old) = self.applied.take().filter(|old| {
                (request.effects != super::effects::Effects::ORIGINAL
                    || old.effects == super::effects::Effects::ORIGINAL)
                    && (old.filter == Filter::OFF
                        || (old.decoder == request.decoder
                            && old.filter.same_motion_input(request.filter)))
                    && (old.display_motion.is_none() || request.display_motion.is_some())
                    && (!old.hdr_output || request.hdr_output)
                    && (request.decoder != Decoder::Sw || old.decoder == Decoder::Sw)
                    && *old != request
                    && *old != Presentation::SAFE
            }) {
                match apply(old) {
                    Ok(()) => {
                        self.applied = Some(old);
                        return Some(Err(format!("{error}. Restored previous settings.")));
                    }
                    Err(e) => error.push_str(&format!(". Rollback failed ({e})")),
                }
            }
            if request != Presentation::SAFE {
                match apply(Presentation::SAFE) {
                    Ok(()) => {
                        self.applied = Some(Presentation::SAFE);
                        error.push_str(". Using software compatibility mode.");
                    }
                    Err(e) => error.push_str(&format!(". Compatibility fallback failed ({e})")),
                }
            }
            return Some(Err(error));
        }
        self.applied = Some(request);
        Some(Ok(()))
    }
}

fn equivalent(name: &CStr, a: &str, b: &str) -> bool {
    a == b
        || (name == c"target-peak"
            && a.parse::<f64>()
                .ok()
                .zip(b.parse::<f64>().ok())
                .is_some_and(|(a, b)| a == b))
}

impl Player {
    pub fn configure(&mut self, settings: Presentation) -> Result<(), Error> {
        if !matches!(
            settings.scaler,
            "bilinear" | "bicubic" | "spline36" | "ewa_lanczossharp"
        ) || settings
            .peak_nits
            .is_some_and(|n| !(100..=10000).contains(&n))
        {
            return Err(Error::InvalidValue);
        }
        if settings.effects.provider != super::effects::Provider::Off
            || (super::effects::Effects {
                provider: settings.filter.provider(),
                ..settings.effects
            })
            .validate()
            .is_err()
        {
            return Err(Error::InvalidValue);
        }
        // Stage fallible disk reads before replacing any live graph.
        self.prepare_effects(settings.effects)?;
        self.apply_display_motion(settings.display_motion)?;
        self.apply_filter(settings.filter)?;
        self.apply_effects(settings.effects)?;
        let hdr = settings.hdr_output;
        let peak = if hdr {
            settings
                .peak_nits
                .map_or_else(|| "auto".into(), |v| v.to_string())
        } else {
            "100".into()
        };
        let options = [
            (c"target-trc", if hdr { "pq" } else { "srgb" }),
            (c"target-prim", if hdr { "bt.2020" } else { "bt.709" }),
            (c"target-peak", peak.as_str()),
            (c"target-colorspace-hint", if hdr { "yes" } else { "no" }),
            (c"tone-mapping", settings.tone.option()),
            (c"scale", settings.effects.scaler(settings.scaler)),
            (
                c"dscale",
                if settings.effects.scale == crate::effects::Scale::Spline36 {
                    "spline36"
                } else {
                    "hermite"
                },
            ),
            // Keep the operation that may restart decoding last.
            (c"hwdec", settings.decoder.mpv()),
        ];
        for (key, value) in options {
            if self.string(key).is_some_and(|s| equivalent(key, &s, value)) {
                continue;
            }
            self.set(key, value)?;
            if let Some(actual) = self.string(key)
                && !equivalent(key, &actual, value)
            {
                return Err(Error::Mpv {
                    action: format!("verify {}", key.to_string_lossy()),
                    message: format!("requested {value}, read {actual}"),
                });
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const AUTO: Presentation = Presentation {
        decoder: Decoder::Auto,
        scaler: "bicubic",
        ..Presentation::SAFE
    };
    const HDR: Presentation = Presentation {
        hdr_output: true,
        ..AUTO
    };

    #[test]
    fn renderer_feedback_requires_two_explicit_sdr_readings() {
        let mut c = Configuration::default();
        for sample in [
            Some("srgb"),
            None,
            Some("bt.1886"),
            Some("pq"),
            Some("srgb"),
            Some("linear"),
            Some("gamma2.2"),
        ] {
            assert!(!c.repeated_sdr(sample));
        }
        assert!(c.repeated_sdr(Some("srgb")));
    }

    #[test]
    fn rollback_previous_then_bound_retries() {
        let mut state = Configuration::default();
        state.update(AUTO, |_| Ok(())).unwrap().unwrap();
        let mut calls = vec![];
        let result = state.update(HDR, |p| {
            calls.push(p);
            if p == HDR {
                Err("rejected".into())
            } else {
                Ok(())
            }
        });
        assert!(result.unwrap().is_err());
        assert_eq!(calls, [HDR, AUTO]);
        assert_eq!(state.applied, Some(AUTO));
        assert!(state.update(HDR, |_| panic!("loop")).is_none());
        state.retry();
        state.update(HDR, |_| Ok(())).unwrap().unwrap();
        assert_eq!(state.applied, Some(HDR));
    }

    #[test]
    fn safe_is_not_repeated_if_already_the_previous_setting() {
        let mut c = Configuration::default();
        c.update(Presentation::SAFE, |_| Ok(())).unwrap().unwrap();
        let mut calls = vec![];
        c.update(AUTO, |p| {
            calls.push(p);
            Err("failed".into())
        })
        .unwrap()
        .unwrap_err();
        assert_eq!(calls, [AUTO, Presentation::SAFE]);
        assert_eq!(c.applied, None);
    }

    #[test]
    fn failed_restore_tries_safe_once() {
        let mut state = Configuration::default();
        state.update(AUTO, |_| Ok(())).unwrap().unwrap();
        let mut calls = vec![];
        state
            .update(HDR, |p| {
                calls.push(p);
                if p == Presentation::SAFE {
                    Ok(())
                } else {
                    Err("lost".into())
                }
            })
            .unwrap()
            .unwrap_err();
        assert_eq!(calls, [HDR, AUTO, Presentation::SAFE]);
        assert_eq!(state.applied, Some(Presentation::SAFE));
        assert!(state.update(HDR, |_| panic!()).is_none());
        state.update(AUTO, |_| Ok(())).unwrap().unwrap();
    }

    #[test]
    fn failed_bypass_never_restores_a_faulting_hook() {
        let mut state = Configuration::default();
        let mut effect = AUTO;
        effect.effects.denoise = true;
        state.update(effect, |_| Ok(())).unwrap().unwrap();
        state
            .update(AUTO, |p| {
                assert_ne!(p, effect);
                if p == AUTO {
                    Err("failed".into())
                } else {
                    Ok(())
                }
            })
            .unwrap()
            .unwrap_err();
        assert_eq!(state.applied, Some(Presentation::SAFE));
    }
    #[test]
    fn loss_of_hdr_never_rolls_back_to_pq() {
        let mut state = Configuration::default();
        state.update(HDR, |_| Ok(())).unwrap().unwrap();
        let mut calls = vec![];
        state
            .update(AUTO, |p| {
                calls.push(p);
                Err("removed".into())
            })
            .unwrap()
            .unwrap_err();
        assert_eq!(calls, [AUTO, Presentation::SAFE]);
        assert_eq!(state.applied, None);
        assert!(state.update(AUTO, |_| panic!()).is_none());
    }
}
