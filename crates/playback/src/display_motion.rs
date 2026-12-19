//! GPU-resident frame interpolation via mpv's public motion option only.
//! Raw frame_interp overrides can abort older gpu-next builds.
use crate::{
    Error, Player, Presentation,
    enhancement::Platform,
    motion::{Processing, Protection},
};
use std::{
    ffi::CStr,
    time::{Duration, Instant},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DisplayMotion {
    scale: u8,
    steps: u8,
    trust: i8,
}
impl DisplayMotion {
    fn settings(self) -> [(&'static CStr, String); 5] {
        [
            (c"motion-scale", format!("{:.2}", self.scale as f32 / 100.)),
            (
                c"motion-strength",
                format!("{:.2}", self.trust as f32 / 100.),
            ),
            (c"motion-trace-steps", self.steps.to_string()),
            (c"video-sync", "display-resample".into()),
            (c"interpolation", "motion".into()),
        ]
    }
}

impl Player {
    pub(super) fn probe_display_controls(&mut self) -> Result<bool, Error> {
        if !self.display_capable() {
            return Ok(false);
        }
        self.apply_display_motion(Some(DisplayMotion {
            scale: 50,
            steps: 3,
            trust: 0,
        }))?;
        self.apply_display_motion(None)?;
        Ok(true)
    }
    pub fn display_capable(&self) -> bool {
        self.string(c"option-info/interpolation/choices")
            .is_some_and(|v| v.split(',').any(|k| k.trim() == "motion"))
            && self.number(c"motion-scale").is_some()
    }
    pub(super) fn apply_display_motion(
        &mut self,
        next: Option<DisplayMotion>,
    ) -> Result<(), Error> {
        if next == self.managed.display_active
            && (next.is_some() || self.managed.display_defaults.is_empty())
        {
            return Ok(());
        }
        let options = if let Some(config) = next {
            if !self.display_capable() {
                return Err(Error::InvalidValue);
            }
            let settings = config.settings();
            if self.managed.display_defaults.is_empty() {
                self.managed.display_defaults = settings
                    .iter()
                    .rev()
                    .map(|(k, _)| Ok((*k, self.string(k).ok_or(Error::InvalidValue)?)))
                    .collect::<Result<_, Error>>()?;
            }
            settings.to_vec()
        } else {
            self.managed.display_defaults.clone()
        };
        self.managed.display_active = None;
        for (key, value) in options {
            let matches = || {
                self.string(key).is_some_and(|s| {
                    s == value
                        || s.parse::<f64>()
                            .ok()
                            .zip(value.parse::<f64>().ok())
                            .is_some_and(|(a, b)| (a - b).abs() < 1e-5)
                })
            };
            if !matches() {
                self.set(key, &value)?;
                if !matches() {
                    return Err(Error::InvalidValue);
                }
            }
        }
        if next.is_none() {
            self.managed.display_defaults.clear()
        }
        self.managed.display_active = next;
        Ok(())
    }
}

#[derive(Default, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DisplayReport {
    pub status: &'static str,
    pub reason: &'static str,
    pub motion_ms: Option<f64>,
    pub scale: Option<u8>,
    pub synced: bool,
}

#[derive(Default, Clone)]
pub(super) struct Watch {
    last: Option<(Instant, i64)>,
    misses: u8,
    missing: u8,
    observed: bool,
    reduced: bool,
    pub failed: bool,
    ms: Option<f64>,
}

impl Watch {
    pub fn plan(
        &mut self,
        p: &Player,
        opts: Processing,
        platform: Platform,
        target: &mut Presentation,
    ) -> DisplayReport {
        let mut r = DisplayReport {
            status: "Unsupported",
            ..Default::default()
        };
        let Some(hz) = platform.refresh.filter(|v| v.is_finite() && *v > 0.) else {
            r.reason = "Waiting for display refresh.";
            return r;
        };
        let v = &p.state.details;
        if !p.display_capable() {
            r.reason = "This libmpv lacks native motion interpolation. Use Motion with FFmpeg or a compatible gpu-next build.";
            return r;
        }
        if !platform.hardware
            || p.string(c"current-vo").as_deref() != Some("gpu-next")
            || p.string(c"current-gpu-context").as_deref() != Some("d3d11")
        {
            r.reason = "GPU Motion requires the active Windows gpu-next renderer.";
            return r;
        }
        if self.failed {
            r.status = "Failed";
            r.reason = "GPU Motion stopped after missing passes, pressure or rejection. Retry after checking diagnostics.";
            return r;
        }
        if hz > opts.maximum as f64 + 0.1 || v.fps.is_none_or(|f| f * v.speed >= hz - 0.1) {
            r.status = "Suspended";
            r.reason = "Display rate must exceed playing FPS and fit Maximum FPS.";
            return r;
        }
        let Some([w, h, ..]) = p.geometry() else {
            r.reason = "Waiting for the video window.";
            return r;
        };
        let reserve = (w * h * 8 * 10) as u64;
        if reserve.div_ceil(1024 * 1024) > platform.available_mib() {
            self.failed = p.managed.display_active.is_some();
            r.reason = "Insufficient GPU headroom for the motion cache. Reduce the window size.";
            return r;
        }
        if !opts.permits() {
            r.status = "Confirmation required";
            r.reason = "Experimental display-rate GPU processing may be expensive.";
            return r;
        }
        let config = DisplayMotion {
            scale: if self.reduced { 50 } else { opts.motion_scale },
            steps: if self.reduced {
                opts.steps.min(1)
            } else {
                opts.steps
            },
            trust: opts.trust,
        };
        r.scale = Some(config.scale);
        target.display_motion = Some(config);
        r.status = "Initialized";
        if p.managed.display_active != Some(config) {
            self.last = None;
            self.observed = false;
            self.ms = None;
            self.misses = 0;
            self.missing = 0;
            r.status = "Requested";
            return r;
        }
        if p.state.paused || v.buffering || v.seeking {
            self.last = None;
            self.misses = 0;
            self.missing = 0;
            r.status = "Suspended";
            r.reason = "Waiting for playback.";
            return r;
        }
        r.synced = p.flag(c"display-sync-active") == Some(true);
        let drops = v.dropped.unwrap_or_default();
        if self
            .last
            .is_none_or(|(t, _)| t.elapsed() >= Duration::from_secs(1))
        {
            let last = self.last.replace((Instant::now(), drops));
            let pass = p.sample_pass(c"motion");
            self.observed = r.synced && pass.is_some();
            self.ms = pass.and_then(|v| v.0);
            if let Some((_, before)) = last {
                self.missing = if self.observed { 0 } else { self.missing + 1 };
                let pressure = drops - before >= 2
                    || p.number(c"avsync").is_some_and(|n| n.abs() > 0.1)
                    || self.ms.is_some_and(|ms| ms > 1000. / hz);
                self.misses = if pressure { self.misses + 1 } else { 0 };
                let limit = match opts.protection {
                    Protection::Automatic => 3,
                    Protection::Warn => 5,
                    Protection::Manual => 8,
                };
                if self.missing >= 5 || self.misses >= limit {
                    if self.missing < 5 && !self.reduced && (config.scale > 50 || config.steps > 1)
                    {
                        self.reduced = true;
                        self.misses = 0;
                    } else {
                        self.failed = true;
                        target.display_motion = None;
                        r.status = "Failed";
                        r.reason =
                            "No sustained motion evidence or missed deadlines. GPU Motion stopped.";
                        return r;
                    }
                }
            }
        }
        r.motion_ms = self.ms;
        if self.observed && r.synced {
            r.status = if self.reduced {
                "Automatically reduced"
            } else {
                "Active"
            };
            r.reason = "Motion estimation passes observed. Individual frames can still blend.";
        } else {
            r.reason = "Waiting for display sync and motion pass evidence."
        }
        r
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn uses_native_controls_only_and_sets_clock_before_motion() {
        let settings = DisplayMotion {
            scale: 75,
            steps: 7,
            trust: -25,
        }
        .settings();
        assert_eq!(
            settings.map(|(_, v)| v),
            ["0.75", "-0.25", "7", "display-resample", "motion"]
        );
    }
}
