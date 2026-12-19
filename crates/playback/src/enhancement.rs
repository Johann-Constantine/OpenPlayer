//! Playback protection. Validate on each snapshot, measure at most once a
//! second, and never promote a load-shed configuration without a new request.
use crate::motion::{Processing, Protection};
use crate::{Player, Presentation, effects::*};
use serde::Serialize;
use std::{
    collections::VecDeque,
    time::{Duration, Instant},
};

#[derive(Clone, Copy, Default)]
pub struct Platform {
    pub reserved_mib: u64,
    pub confirmed: bool,
    pub nvidia_installed: bool,
    pub vendor: Option<u32>,
    pub hdr_ready: bool,
    pub hdr_peak: Option<u32>,
    pub display: (u64, Option<usize>),
    pub refresh: Option<f64>,
    pub battery: bool,
    pub hardware: bool,
    pub memory: Option<[u64; 2]>, // renderer or tightest known local segment [budget, process usage] MiB
}

impl Report {
    pub fn hold_previous(&self) -> bool {
        let blocked = |status: &str, reason: &str| {
            matches!(
                status,
                "Confirmation required"
                    | "Unsupported input"
                    | "Unsupported"
                    | "Memory protection"
                    | "Failed"
            ) || (status == "Unavailable" && !reason.starts_with("Waiting"))
        };
        blocked(self.status, self.reason)
            || blocked(self.provider.status, self.provider.reason)
            || (self.requested.provider != Provider::Motion
                && blocked(self.display_motion.status, self.display_motion.reason))
    }

    pub fn reconcile_state(&mut self, applied: Option<Presentation>, ticket: u64) {
        use crate::compatibility::state;
        self.ticket = ticket;
        self.compatibility = crate::compatibility::classification(self);
        self.processor_state = state(
            self.provider.status,
            self.requested.provider != Provider::Off,
            applied.is_some_and(|a| a.filter.provider() == self.requested.provider),
        );
        self.shader_state = state(
            self.shader_status,
            (Effects {
                provider: Provider::Off,
                ..self.requested
            }) != Effects::ORIGINAL
                && self.provider.status != "Bypassed",
            applied.is_some_and(|a| a.effects != Effects::ORIGINAL),
        );
    }
}

impl Platform {
    pub(super) fn available_mib(self) -> u64 {
        self.memory
            .map(|[budget, used]| budget.saturating_sub(used) / 2)
            .unwrap_or(256)
            .saturating_sub(self.reserved_mib)
    }
}

#[derive(Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    pub route: &'static str,
    pub ticket: u64,
    pub compatibility: &'static str,
    pub processor_state: crate::compatibility::State,
    pub shader_state: crate::compatibility::State,
    pub display_motion: crate::display_motion::DisplayReport,
    pub interaction: &'static str,
    pub shader_status: &'static str,
    pub shader_reason: &'static str,
    pub provider: crate::providers::Evidence,
    pub adaptive_supported: bool,
    pub requested: Effects,
    pub effective: Option<Effects>,
    pub status: &'static str,
    pub reason: &'static str,
    pub order: Vec<String>,
    pub frame_ms: Option<f64>,
    pub estimate_mib: u64,
    pub memory: Option<[u64; 2]>,
    pub output: Option<[i64; 2]>,
    pub percentiles: Option<[f64; 3]>,
    pub samples: usize,
    pub observed: Vec<String>,
}

#[derive(Default, Clone)]
pub struct Guard {
    options: Processing,
    display_watch: crate::display_motion::Watch,
    provider: crate::providers::Monitor,
    generation: u64,
    request: Effects,
    bypass: bool,
    reduced: Option<Effects>,
    reduction_reason: &'static str,
    failed: bool,
    pressure: u8,
    drops: Option<i64>,
    sampled: Option<Instant>,
    samples: VecDeque<f64>,
    observed: Vec<String>,
    measuring: Effects,
    last_size: Option<[i64; 4]>,
    timed_out: u8,
    confirmed: bool,
}

#[derive(Default)]
struct Input {
    width: i64,
    height: i64,
    output: [i64; 2],
    yuv: bool,
    subsampled: bool,
    interval: Option<f64>,
    platform: Platform,
}
pub(super) fn interval(fps: Option<f64>, speed: f64) -> Option<f64> {
    fps.map(|f| f * speed)
        .filter(|v| v.is_finite() && *v > 0.)
        .map(|v| 1000. / v)
}
fn estimate(e: Effects, input: &Input) -> u64 {
    // Admission estimate, not a measurement or total process VRAM. Reserve
    // RGBA16F intermediates including extra CNN and output surfaces.
    let src = (input.width * input.height) as u64;
    let dst = input.output.iter().product::<i64>() as u64;
    let mut planes = 2
        + u64::from(e.smart.is_some()) * 2
        + u64::from(e.restore) * 8
        + u64::from(e.chroma == Chroma::Krig) * if e.upscale == Upscale::Fsrcnn { 12 } else { 3 }
        + u64::from(e.denoise) * 2;
    planes += match e.upscale {
        Upscale::Off => 0,
        Upscale::Small => 10,
        Upscale::Fsrcnn => 18,
        _ => 32,
    };
    ((src * planes + dst * (2 + u64::from(e.sharpen > 0) * 2)) * 8).div_ceil(1024 * 1024)
}
fn lower(mut e: Effects) -> Effects {
    if e.fast() {
        e.upscale = Upscale::Small
    } else if e.upscale != Upscale::Off {
        e.upscale = Upscale::Off
    } else if e.restore {
        e.restore = false
    } else if e.chroma == Chroma::Krig {
        e.chroma = Chroma::Bicubic
    } else if e.smart.is_some() {
        e.smart = None
    } else if e.sharpen != 0 || e.denoise {
        e.sharpen = 0;
        e.denoise = false
    } else {
        return Effects::ORIGINAL;
    }
    e
}
const MEMORY_LIMIT: &str =
    "Reduced to reserve GPU memory. Use a smaller window and retry after freeing memory.";
fn admit(mut e: Effects, i: &Input) -> (Effects, &'static str) {
    let mut reason = "";
    if e.sharpen > 0 && !adaptive_supported() {
        e.sharpen = 0;
        reason = "Adaptive sharpen disabled under Wine after a WineD3D fault.";
    }
    let factor = if e.upscale == Upscale::Fsrcnn {
        130
    } else {
        120
    };
    if e.upscale != Upscale::Off
        && (i.output[0] * 100 <= i.width * factor || i.output[1] * 100 <= i.height * factor)
    {
        if matches!(e.upscale, Upscale::FastA | Upscale::FastB) {
            e.restore = true;
        }
        e.upscale = Upscale::Off;
        if i.output == [i.width, i.height] {
            reason = if e.restore {
                "Native size. Using restoration without enlargement."
            } else {
                "Native size. No enlargement needed."
            };
        } else {
            e.scale = Scale::Spline36;
            reason = if i.output[0] < i.width || i.output[1] < i.height {
                "Downscaling with Spline36. Neural enlargement is unnecessary."
            } else {
                "Below the shader's two-axis threshold. Using Spline36 for mild enlargement."
            };
        }
    }
    if e.upscale == Upscale::Fsrcnn && !i.yuv {
        e.upscale = Upscale::Off;
        e.scale = Scale::Spline36;
        reason = "No separate luma plane. Using Spline36 instead of FSRCNNX."
    }
    if e.chroma != Chroma::Off && !i.subsampled {
        e.chroma = Chroma::Off;
        reason = "Chroma reconstruction requires horizontally subsampled YUV."
    }
    if !i.platform.hardware && e != Effects::ORIGINAL {
        return (
            Effects::ORIGINAL,
            "No local hardware adapter verified by the scanner.",
        );
    }
    let available = i.platform.available_mib();
    while e != Effects::ORIGINAL {
        let neural = e.upscale != Upscale::Off || e.restore;
        let heavy = e.fast() || e.upscale == Upscale::Fsrcnn || e.restore;
        if estimate(e, i) > available {
            reason = MEMORY_LIMIT;
        } else if neural
            && !i.platform.confirmed
            && (i.platform.battery
                || i.interval.is_none()
                || heavy && (i.platform.memory.is_none() || i.interval.is_some_and(|t| t < 20.)))
        {
            reason = "Reduced for power, cadence or unknown GPU budget. Try Efficient on AC power.";
        } else {
            break;
        }
        e = lower(e);
    }
    (e, reason)
}
impl Guard {
    pub fn processing(&mut self, options: Processing) -> Result<(), String> {
        options.validate()?;
        if self.options != options {
            let prior = self.options;
            if (
                prior.display_motion,
                prior.steps,
                prior.trust,
                prior.motion_scale,
                prior.maximum,
            ) != (
                options.display_motion,
                options.steps,
                options.trust,
                options.motion_scale,
                options.maximum,
            ) {
                self.display_watch = Default::default();
            }
            // Unrelated policy and confirmation changes must not clear a pressure latch.
            let fixed_rate = |o: Processing| Processing {
                confirmed: false,
                protection: Protection::Automatic,
                display_motion: false,
                steps: 0,
                trust: 0,
                motion_scale: 50,
                ..o
            };
            if self.request.provider == Provider::Motion && fixed_rate(prior) != fixed_rate(options)
            {
                self.provider = Default::default();
            }
            self.options = options;
        }
        Ok(())
    }

    pub fn display_rejected(&mut self) {
        self.display_watch.failed = true;
    }
    pub fn provider_rejected(&mut self) {
        self.provider.failure =
            Some("Renderer rejected this provider. Check diagnostics before retrying.");
    }

    pub fn request(
        &mut self,
        generation: u64,
        request: Effects,
        bypass: bool,
        retry: bool,
    ) -> Result<(), String> {
        request.validate()?;
        if self.generation != generation || self.request != request || retry {
            let same_provider = !retry
                && self.generation == generation
                && self.request.provider == request.provider;
            let provider = if same_provider {
                std::mem::take(&mut self.provider)
            } else {
                Default::default()
            };
            let display_watch = if !retry && generation == self.generation {
                std::mem::take(&mut self.display_watch)
            } else {
                Default::default()
            };
            *self = Self {
                display_watch,
                provider,
                options: self.options,
                generation,
                request,
                ..Self::default()
            };
        }
        self.bypass = bypass;
        Ok(())
    }
    fn pressure(&mut self, bad: bool, e: Effects) {
        self.pressure = if bad { self.pressure + 1 } else { 0 };
        if self.pressure
            >= match self.options.protection {
                Protection::Automatic => 3,
                Protection::Warn => 5,
                Protection::Manual => 8,
            }
        {
            self.reduced = Some(lower(e));
            self.reduction_reason = "Sustained GPU time, frame drops or A/V drift. Reduced until retry or a new selection.";
            self.pressure = 0;
        }
    }
    fn monitor(&mut self, p: &Player, e: Effects, frame: Option<f64>) {
        let details = &p.state.details;
        if e != self.measuring {
            self.confirmed = false;
            self.timed_out = 0;
            self.samples.clear();
            self.observed.clear();
            self.measuring = e;
            self.drops = None;
            self.pressure = 0;
            self.sampled = Some(Instant::now());
        }
        if p.state.paused || details.seeking || details.buffering {
            self.drops = None;
            self.pressure = 0;
            self.sampled = Some(Instant::now());
            return;
        }
        if self
            .sampled
            .is_some_and(|t| t.elapsed() < Duration::from_secs(1))
        {
            return;
        }
        self.sampled = Some(Instant::now());
        let drops = details.dropped.unwrap_or_default()
            + p.integer(c"decoder-frame-drop-count").unwrap_or_default();
        let sustained = self.drops.replace(drops).is_some_and(|n| drops - n >= 2);
        let mut slow = false;
        if let Some((ms, names)) = p.render_sample(false) {
            self.observed = e
                .shaders()
                .iter()
                .filter(|s| names.iter().any(|n| n.contains(s.marker)))
                .map(|s| s.marker.to_owned())
                .collect();
            self.observed.dedup();
            // A hook path can be accepted but skipped. AutoDownscale helpers
            // are conditional, and Fast's final S pass can be skipped too.
            let shaders = e.shaders();
            let missing = shaders.iter().any(|s| {
                s.marker != "AutoDownscale" && !self.observed.iter().any(|m| m == s.marker)
            });
            self.timed_out = if missing {
                self.timed_out.saturating_add(1)
            } else {
                0
            };
            if self.timed_out >= 3 {
                self.failed = true;
            }
            for marker in ["debanding", "dithering", "upscaling"] {
                if names.iter().any(|n| n.contains(marker)) {
                    self.observed.push(marker.to_owned())
                }
            }
            self.confirmed = !missing
                && (!shaders.is_empty()
                    || e.deband > 0 && self.observed.iter().any(|n| n == "debanding")
                    || e.scale != Scale::Off && names.iter().any(|n| n.contains(e.scaler(""))));

            if let Some(t) = ms {
                if self.samples.len() >= 120 {
                    self.samples.pop_front();
                }
                self.samples.push_back(t);
                slow = frame.is_some_and(|f| t > f * 0.8);
            }
        }
        let drift = p.number(c"avsync").is_some_and(|v| v.abs() > 0.1);
        self.pressure(slow || sustained || drift, e);
    }
    pub fn plan(
        &mut self,
        p: &mut Player,
        target: &mut Presentation,
        mut platform: Platform,
    ) -> Report {
        let saved = (self.request, self.options);
        let mut explanation = "";
        if self.request.provider != Provider::Off
            && !self.bypass
            && self.generation == p.generation()
            && p.state.has_video
            && !p.device_lost
        {
            let route = crate::planner::plan(
                p,
                target,
                self.request,
                self.options,
                platform,
                self.display_watch.failed,
            );
            explanation = route.explanation;
            target.decoder = route.decoder;
            if route.display {
                self.request.provider = Provider::Off;
                self.options.display_motion = true;
            }
        }
        let mut display = crate::display_motion::DisplayReport::default();
        if self.options.display_motion
            && !self.bypass
            && self.generation == p.generation()
            && self.request.provider != Provider::Motion
            && !p.device_lost
            && p.state.has_video
        {
            display = self.display_watch.plan(p, self.options, platform, target);
            if target.display_motion.is_some()
                && let Some([w, h, ..]) = p.geometry()
            {
                platform.reserved_mib += (w * h * 80) as u64 / (1024 * 1024) + 1;
            }
        }
        // A GPU option can exist without a usable D3D11 route or enough memory.
        // Admit at most one fixed-rate alternative, retaining explicit load prompts.
        if saved.0.provider == Provider::Motion
            && self.options.display_motion
            && matches!(display.status, "Unsupported" | "Failed")
            && !display.reason.starts_with("Waiting")
        {
            (self.request, self.options) = saved;
            self.display_watch.failed = true;
            let route = crate::planner::plan(p, target, self.request, self.options, platform, true);
            target.decoder = route.decoder;
            explanation = route.explanation;
        }
        let mut r = self.plan_picture(p, target, platform);
        r.output = r.output.or_else(|| p.geometry().map(|[_, _, w, h]| [w, h]));
        if !display.status.is_empty() {
            if r.status == "Original" || display.status == "Confirmation required" {
                r.status = display.status;
                r.reason = display.reason;
            }
            if target.display_motion.is_some() {
                r.order.push("GPU Motion · display clock".into());
                r.estimate_mib += platform.reserved_mib;
            }
            r.display_motion = display;
        }
        r.route = explanation;
        (self.request, self.options) = saved;
        r.interaction = if self.request.smart.is_some() && self.request.sharpen > 0 {
            "Redundant sharpening can amplify noise and create halos."
        } else if self.request.chroma == Chroma::Krig && self.request.upscale == Upscale::Fsrcnn {
            "KrigBilateral follows doubled luma. High GPU cost. Check color edges."
        } else {
            r.provider.conversion.unwrap_or_default()
        };
        r
    }
    fn plan_picture(
        &mut self,
        p: &mut Player,
        target: &mut Presentation,
        mut platform: Platform,
    ) -> Report {
        let failure = std::mem::take(&mut p.managed.failed);
        let mut report = Report {
            status: "Original",
            provider: crate::providers::Evidence::read(p, platform),
            adaptive_supported: adaptive_supported(),
            memory: platform.memory,
            ..Report::default()
        };
        if self.generation != p.generation() || self.request == Effects::ORIGINAL {
            return report;
        }
        report.requested = self.request;
        self.failed |= failure || p.device_lost;
        if self.failed {
            report.status = "Failed";
            report.reason = "Renderer reported an error. Optional processing stopped. Retry after checking the device.";
            return report;
        }
        if self.bypass {
            report.provider.status = "Bypassed";
            self.sampled = Some(Instant::now());
            self.drops = None;
            self.pressure = 0;
            return report;
        }
        let shaders = Effects {
            provider: Provider::Off,
            ..self.request
        };
        let processor = self.request.provider != Provider::Off;
        if processor {
            self.provider
                .plan(p, platform, target, &mut report, self.options);
            report.provider.status = report.status;
            report.provider.reason = report.reason;
            if shaders == Effects::ORIGINAL {
                return report;
            }
            if target.filter.provider() != Provider::Off {
                platform.reserved_mib += report.estimate_mib;
            } else {
                report.estimate_mib = 0;
            }
        }
        platform.confirmed = self.options.permits();
        let mut report = self.shader_plan(p, target, platform, shaders, report);
        report.shader_status = report.status;
        report.shader_reason = report.reason;
        if processor
            && !matches!(
                report.status,
                "Failed"
                    | "Unsupported"
                    | "Automatically reduced"
                    | "Performance warning"
                    | "Confirmation required"
            )
        {
            report.status = report.provider.status;
            report.reason = report.provider.reason;
        }
        report
    }

    fn shader_plan(
        &mut self,
        p: &mut Player,
        target: &mut Presentation,
        platform: Platform,
        shaders: Effects,
        mut report: Report,
    ) -> Report {
        let v = &p.state.details;
        let Some(((w, h), [_, _, ow, oh])) =
            v.width
                .zip(v.height)
                .zip(p.geometry())
                .filter(|((w, h), _)| {
                    p.state.has_video && (1..=32768).contains(w) && (1..=32768).contains(h)
                })
        else {
            report.status = "Waiting for video";
            return report;
        };
        let source = p.decoded_size().unwrap_or([w, h]);
        let crop = p.visible_size(source);
        let filtered = target.filter.size(source);
        let mut visible: [i64; 2] =
            std::array::from_fn(|i| (filtered[i] * crop[i] / source[i].max(1)).max(1));
        if p.integer(c"video-params/rotate")
            .unwrap_or_default()
            .rem_euclid(180)
            == 90
        {
            visible.swap(0, 1);
        }
        let [w, h] = visible;
        report.output = Some([ow, oh]);
        let fps = p.number(c"estimated-vf-fps").filter(|n| *n > 0.);
        let cadence = match (v.fps, fps) {
            (Some(a), Some(b)) => Some(a.max(b)),
            (a, b) => a.or(b),
        };
        report.frame_ms = if target.filter.provider() == Provider::Motion {
            report.frame_ms
        } else {
            interval(cadence, v.speed)
        };
        if self.last_size.replace([w, h, ow, oh]) != Some([w, h, ow, oh]) {
            self.measuring = Effects::ORIGINAL;
        }
        if target.hdr_output
            || !matches!(
                v.transfer.as_deref(),
                Some(
                    "bt.1886" | "srgb" | "gamma2.2" | "gamma2.4" | "bt.709" | "bt.601" | "gamma2.8"
                )
            )
            || v.primaries.as_deref() == Some("bt.2020")
        {
            report.status = "Unsupported";
            report.reason =
                "Original display mapping retained for HDR, wide gamut or unknown transfer.";
            return report;
        }
        if p.string(c"current-vo").as_deref() != Some("gpu-next")
            || p.string(c"current-gpu-context").as_deref() != Some("d3d11")
        {
            report.status = "Unsupported";
            report.reason = "Enhancements require gpu-next on D3D11.";
            return report;
        }
        let fmt = p.pixel_info().0.unwrap_or_default();
        let subsampled = ["420", "422", "nv12", "nv21", "p010", "p012", "p016"]
            .iter()
            .any(|s| fmt.contains(s));
        let input = Input {
            width: w,
            height: h,
            output: [ow, oh],
            platform,
            subsampled,
            yuv: subsampled || fmt.contains("444"),
            interval: report.frame_ms,
        };
        let (mut e, reason) = admit(self.reduced.unwrap_or(shaders), &input);
        let warning = reason.starts_with("Reduced for power");
        if reason == MEMORY_LIMIT {
            self.reduced = Some(e);
            self.reduction_reason = reason;
        }
        if e != Effects::ORIGINAL {
            self.monitor(p, e, report.frame_ms);
            if self.failed {
                report.status = "Failed";
                report.reason = "Expected shader passes missing from three fresh renderer samples. Switched to Original.";
                return report;
            }
            if let Some(reduced) = self.reduced {
                e = admit(reduced, &input).0;
            }
        }
        report.reason = if self.reduced.is_some() {
            self.reduction_reason
        } else {
            reason
        };
        report.status = if warning {
            "Confirmation required"
        } else if self.pressure > 0 {
            report.reason = "Frame deadline, drops or A/V drift under pressure. Sustained load will reduce effects.";
            "Performance warning"
        } else if e == shaders && self.confirmed && self.measuring == e {
            "Active"
        } else if e == shaders {
            "Configured"
        } else if !platform.hardware {
            "Unsupported"
        } else {
            "Automatically reduced"
        };
        target.effects = e;
        if e != Effects::ORIGINAL {
            report.estimate_mib += estimate(e, &input);
            report.order.extend(e.order(target.scaler));
            if self.measuring != e {
                return report;
            }
            report.observed = self.observed.clone();
            report.samples = self.samples.len();
            if report.samples > 0 {
                let mut sorted: Vec<_> = self.samples.iter().copied().collect();
                sorted.sort_by(f64::total_cmp);
                report.percentiles =
                    Some([50, 95, 99].map(|q| sorted[(sorted.len() * q).div_ceil(100) - 1]));
            }
        }
        report
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> Input {
        Input {
            width: 1920,
            height: 1080,
            output: [2560, 1440],
            subsampled: true,
            yuv: true,
            interval: Some(41.71),
            platform: Platform {
                hardware: true,
                memory: Some([5120, 512]),
                battery: false,
                ..Platform::default()
            },
        }
    }
    const ANIME: Effects = Effects {
        upscale: Upscale::FastB,
        deband: 30,
        ..Effects::ORIGINAL
    };
    #[test]
    fn frames_and_scaling() {
        assert!((interval(Some(23.976), 1.).unwrap() - 41.708).abs() < 0.01);
        assert_eq!(interval(Some(60.), 2.), Some(1000. / 120.));
        let mut input = fixture();
        assert_eq!(admit(ANIME, &input).0, ANIME);
        input.output = [1920, 1080];
        assert_eq!(admit(ANIME, &input).0.upscale, Upscale::Off);
        assert!(admit(ANIME, &input).0.restore);
        input.output = [2304, 1296];
        assert_eq!(admit(ANIME, &input).0.scale, Scale::Spline36);
        input.output = [2305, 1440];
        assert_eq!(admit(ANIME, &input).0.upscale, Upscale::FastB);
        assert_eq!(
            admit(
                Effects {
                    upscale: Upscale::Fsrcnn,
                    ..ANIME
                },
                &input
            )
            .0
            .upscale,
            Upscale::Off
        );
    }
    #[test]
    fn invalid_or_redundant_combinations_are_rejected() {
        for e in [
            Effects {
                upscale: Upscale::FastC,
                denoise: true,
                ..ANIME
            },
            Effects {
                grain: 12,
                deband: 0,
                ..ANIME
            },
            Effects {
                sharpen: 101,
                ..ANIME
            },
        ] {
            assert!(e.validate().is_err())
        }
        assert_eq!(ANIME.shaders().len(), 6);
        assert_eq!(
            Effects {
                upscale: Upscale::FastC,
                ..ANIME
            }
            .shaders()
            .len(),
            5
        );
        assert_eq!(Effects::default(), Effects::ORIGINAL);
        assert!(Effects::ORIGINAL.shaders().is_empty());
    }
    #[test]
    fn power_and_memory() {
        let mut input = fixture();
        input.platform.battery = true;
        assert_eq!(admit(ANIME, &input).0.upscale, Upscale::Off);
        input.platform.confirmed = true;
        assert_eq!(admit(ANIME, &input).0, ANIME);
        input.platform.reserved_mib = 2304;
        assert_eq!(admit(ANIME, &input).0, Effects::ORIGINAL);
        input.platform.reserved_mib = 0;
        input.platform.memory = Some([1024, 1023]);
        assert_eq!(admit(ANIME, &input).0, Effects::ORIGINAL);
        input.platform.hardware = false;
        assert_eq!(admit(ANIME, &input).0, Effects::ORIGINAL);
    }
    #[test]
    fn manual_still_recovers() {
        let mut g = Guard::default();
        g.processing(Processing {
            protection: Protection::Manual,
            ..Processing::default()
        })
        .unwrap();
        g.request(7, ANIME, false, false).unwrap();
        for _ in 0..7 {
            g.pressure(true, ANIME);
        }
        assert!(g.reduced.is_none());
        g.pressure(true, ANIME);
        assert_eq!(g.reduced.unwrap().upscale, Upscale::Small);
        assert_eq!(g.request, ANIME);
    }
    #[test]
    fn sustained_and_latched() {
        let mut guard = Guard::default();
        guard.request(1, ANIME, false, false).unwrap();
        for bad in [true, true, false, true, true] {
            guard.pressure(bad, ANIME)
        }
        assert!(guard.reduced.is_none());
        guard.pressure(true, ANIME);
        guard.request(1, ANIME, true, false).unwrap();
        guard.request(1, ANIME, false, false).unwrap();
        assert_eq!(guard.reduced.unwrap().upscale, Upscale::Small);
        assert_eq!(guard.request, ANIME);
        assert!(
            guard
                .request(
                    1,
                    Effects {
                        restore: true,
                        ..ANIME
                    },
                    false,
                    false
                )
                .is_err()
        );
        assert_eq!(guard.request, ANIME);
        guard.request(1, ANIME, false, true).unwrap();
        assert!(guard.reduced.is_none());
    }
    #[test]
    fn a_failed_provider_stays_off_through_hold_and_generation_changes_clear_it() {
        let mut guard = Guard::default();
        let request = Effects {
            provider: Provider::Hdr,
            ..Effects::ORIGINAL
        };
        guard.request(1, request, false, false).unwrap();
        guard.provider_rejected();
        guard.request(1, request, true, false).unwrap();
        guard.request(1, request, false, false).unwrap();
        assert!(guard.provider.failure.is_some());
        guard.request(1, request, false, true).unwrap();
        assert!(guard.provider.failure.is_none());
        guard.provider_rejected();
        guard.request(2, request, false, false).unwrap();
        assert!(guard.provider.failure.is_none());
    }

    #[test]
    fn smart_admission_preserves_compatible_controls_and_honors_memory() {
        let smart = Effects {
            smart: Some(Smart::default()),
            deband: 20,
            ..Effects::ORIGINAL
        };
        let mut input = fixture();
        assert_eq!(admit(smart, &input).0, smart);
        assert_eq!(lower(smart).deband, 20);
        assert!(lower(smart).smart.is_none());
        input.platform.memory = Some([512, 511]);
        assert_eq!(admit(smart, &input).0, Effects::ORIGINAL);
        assert_eq!(admit(smart, &input).1, MEMORY_LIMIT);
    }
}

#[test]
fn preflight_keeps_valid_route_for_missing_engine_but_allows_decoder_transition() {
    let mut r = Report::default();
    r.provider.status = "Unavailable";
    r.provider.reason = "Missing dependency";
    assert!(r.hold_previous());
    r.provider.reason = "Waiting for software decoder transition.";
    assert!(!r.hold_previous());
    r.status = "Confirmation required";
    assert!(r.hold_previous());
    assert!(!Report::default().hold_previous());
}
