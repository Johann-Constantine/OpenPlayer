//! Optional pre-VO processing. Only the planner can construct a nonempty
//! Filter. Never accept a filter string, graph, label or rate through IPC.
use super::{
    Decoder, Error, Player, Presentation,
    effects::Provider,
    enhancement::{Platform, Report},
};
use serde::Serialize;
use std::time::{Duration, Instant};

const LABEL: &str = "@openplayer-v4";
const TRACE: Duration = Duration::from_secs(3);

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct Filter {
    provider: Provider,
    // A source transition must renegotiate extension evidence and reset motion
    // even when the provider and nominal scaling factor are unchanged.
    source: [i64; 2],
    milli: u32,
    rate: Option<Rate>,
    cpu: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Rate(u32, u32);

impl Rate {
    fn double(fps: f64) -> Option<Self> {
        [
            Self(48000, 1001),
            Self(48, 1),
            Self(50, 1),
            Self(60000, 1001),
            Self(60, 1),
        ]
        .into_iter()
        .find(|r| (fps * 2. - r.hz()).abs() < 0.005)
    }
    fn hz(self) -> f64 {
        self.0 as f64 / self.1 as f64
    }
}

impl Filter {
    pub(crate) const OFF: Self = Self {
        provider: Provider::Off,
        source: [0; 2],
        milli: 0,
        rate: None,
        cpu: false,
    };

    pub fn provider(self) -> Provider {
        self.provider
    }
    pub(super) fn scaling(self) -> bool {
        matches!(
            self.provider,
            Provider::Standard | Provider::Nvidia | Provider::Intel
        )
    }
    pub(super) fn standard(self) -> Option<Self> {
        matches!(self.provider, Provider::Nvidia | Provider::Intel).then_some(Self {
            provider: Provider::Standard,
            ..self
        })
    }
    fn spec(self) -> Option<String> {
        let options = match self.provider {
            Provider::Off => return None,
            Provider::Hdr => "d3d11vpp=nvidia-true-hdr=yes".into(),
            Provider::Motion if self.cpu => {
                let Rate(n, d) = self.rate?;
                format!("lavfi=[minterpolate=fps={n}/{d}:mi_mode=mci:scd=fdiff]")
            }
            Provider::Motion => "amf_frc=profile=high:fallback=no:future-frame=no".into(),
            mode => {
                let mode = match mode {
                    Provider::Nvidia => "nvidia",
                    Provider::Intel => "intel",
                    _ => "standard",
                };
                format!(
                    "d3d11vpp=scale={}.{:03}:scaling-mode={mode}",
                    self.milli / 1000,
                    self.milli % 1000
                )
            }
        };
        Some(format!("{LABEL}:{options}"))
    }
    pub(super) fn size(self, source: [i64; 2]) -> [i64; 2] {
        if !self.scaling() {
            return source;
        }
        // Match vf_d3d11vpp.c, including single-precision truncation and even alignment.
        source.map(|n| ((n as f32 * (self.milli as f32 / 1000.)) as i64 + 1) & !1)
    }
}

fn enlargement(source: [i64; 2], mut crop: [i64; 2], rotation: i64, fit: [i64; 2]) -> Option<u32> {
    if !matches!(rotation, 0 | 90 | 180 | 270)
        || (0..2).any(|i| {
            !(1..=8192).contains(&source[i])
                || !(1..=source[i]).contains(&crop[i])
                || !(1..=32768).contains(&fit[i])
        })
    {
        return None;
    }
    if rotation % 180 != 0 {
        crop.swap(0, 1);
    }
    let milli = (0..2).fold(4000, |s, i| {
        s.min(1000 * fit[i] / crop[i]).min(8192000 / source[i])
    });
    (milli > 1000).then_some(milli as u32)
}

#[derive(Default, Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
struct Capabilities {
    d3d11vpp: bool,
    amf_frc: bool,
    minterpolate: bool,
}
impl Capabilities {
    fn read(names: &str) -> Self {
        let has = |name| names.split(',').any(|s| s.trim() == name);
        Self {
            d3d11vpp: has("d3d11vpp"),
            amf_frc: has("amf_frc"),
            minterpolate: has("lavfi") && has("minterpolate"),
        }
    }
}

#[derive(Default)]
pub(super) struct Session {
    caps: Capabilities,
    luid: Option<u64>,
    trace_until: Option<Instant>,
    active: Filter,
    owned: bool,
    started: Option<Instant>,
    accepted: bool,
    pub(super) failure: Option<&'static str>,
    pub(super) restarted: u64,
}

impl Session {
    pub(super) fn fail(&mut self, reason: &'static str) {
        if self.active != Filter::OFF {
            self.failure.get_or_insert(reason);
        }
    }
    pub(super) fn message(&mut self, prefix: &[u8], text: &str) {
        if prefix == b"vo/gpu-next/d3d11"
            && let Some(s) = text.strip_prefix("LUID: ")
        {
            let luid = (s.len() == 16)
                .then(|| u64::from_str_radix(s, 16).ok())
                .flatten();
            if self.luid != luid {
                self.fail("D3D11 adapter changed. Retry on the new device.");
            }
            self.luid = luid;
        }
        if self.active == Filter::OFF {
            return;
        }
        if prefix == b"vf" && text.starts_with("Disabling filter openplayer-v4 ") {
            self.fail("mpv disabled the video filter during playback.");
        }
        if prefix == b"amf_frc"
            && self.active.provider == Provider::Motion
            && text.to_ascii_lowercase().contains("failed")
        {
            self.fail("AMF could not configure or process the frame.");
        }
        if prefix != b"d3d11vpp" || self.active.provider == Provider::Motion {
            return;
        }
        let expected = match self.active.provider {
            Provider::Nvidia => "NVIDIA RTX Super Resolution enabled.",
            Provider::Intel => "Intel Video Super Resolution enabled.",
            Provider::Hdr => "NVIDIA RTX Video HDR enabled.",
            _ => "",
        };
        if !expected.is_empty()
            && text == expected
            && self.trace_until.is_some_and(|end| Instant::now() < end)
        {
            self.accepted = true;
        } else if text.starts_with("Failed to enable ")
            || text.contains("not supported")
            || text.contains("requested, but")
        {
            self.fail("The driver rejected the video extension.");
        } else if text.to_ascii_lowercase().contains("failed") {
            self.fail("D3D11 video processing failed.");
        }
    }
}

fn owns(vf: &str) -> bool {
    vf.split(',')
        .any(|s| s.trim_start().starts_with("@openplayer-v4:"))
}

fn rejected() -> Error {
    Error::Mpv {
        action: "video filter".into(),
        message: "Cannot verify the OpenPlayer filter or another video filter is in use.".into(),
    }
}

impl Player {
    pub fn renderer_luid(&self) -> Option<u64> {
        self.filters.luid
    }
    pub(super) fn discover_filters(&mut self) {
        self.filters.caps =
            Capabilities::read(&self.string(c"option-info/vf/choices").unwrap_or_default());
    }
    pub(super) fn log_level(&self, verbose: bool) -> Result<(), Error> {
        let level = if verbose || self.filters.trace_until.is_some() {
            c"v"
        } else {
            c"warn"
        };
        // SAFETY: initialized client, static C strings, serialized by the playback owner.
        self.api.check(
            unsafe { (self.api.request_logs)(self.handle.as_ptr(), level.as_ptr()) },
            "video diagnostics",
        )
    }
    pub(super) fn trace_video(&mut self) {
        if self.log_level(true).is_ok() {
            self.filters.trace_until = Some(Instant::now() + TRACE);
        }
    }
    pub(super) fn end_trace_if_due(&mut self) {
        if self.device_lost {
            self.filters.luid = None;
        }
        if self
            .filters
            .trace_until
            .is_some_and(|t| Instant::now() >= t)
        {
            self.filters.trace_until = None;
            let _ = self.log_level(false);
        }
    }
    pub(super) fn apply_filter(&mut self, next: Filter) -> Result<(), Error> {
        if self.filters.active == next && self.filters.owned == (next != Filter::OFF) {
            return Ok(());
        }
        self.receive_events();
        let vf = self.string(c"vf").ok_or_else(rejected)?;
        if owns(&vf) && !self.filters.owned {
            return Err(rejected());
        }
        if self.filters.owned && owns(&vf) {
            self.command(&["vf", "remove", LABEL])?;
            if owns(&self.string(c"vf").ok_or_else(rejected)?) {
                return Err(rejected());
            }
        }
        self.filters.owned = false;
        self.filters.active = Filter::OFF;
        self.filters.failure = None;
        self.filters.accepted = false;
        self.filters.started = None;
        if let Some(spec) = next.spec() {
            let other = self.string(c"vf").ok_or_else(rejected)?;
            // Arbitrary graphs can hide other scalers, conversions or motion filters.
            // mpv's automatic deinterlacer is outside this user filter list.
            if !other.is_empty() {
                return Err(rejected());
            }
            self.receive_events();
            self.trace_video();
            self.filters.owned = true; // even partial application must be compensated
            self.command(&["vf", "add", &spec])?;
            if !owns(&self.string(c"vf").ok_or_else(rejected)?) {
                return Err(rejected());
            }
            self.filters.active = next;
            self.filters.started = Some(Instant::now());
        }
        Ok(())
    }
    pub(super) fn decoded_size(&self) -> Option<[i64; 2]> {
        Some([
            self.integer(c"video-dec-params/w")?,
            self.integer(c"video-dec-params/h")?,
        ])
    }
    pub(super) fn filtered_size(&self) -> Option<[i64; 2]> {
        Some([
            self.integer(c"video-out-params/w")?,
            self.integer(c"video-out-params/h")?,
        ])
    }
}

#[derive(Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Evidence {
    capabilities: Capabilities,
    vendor: Option<u32>,
    decoded: Option<[i64; 2]>,
    filtered: Option<[i64; 2]>,
    transfer: Option<String>,
    primaries: Option<String>,
    target: Option<String>,
    factor: Option<f64>,
    source_fps: Option<f64>,
    target_fps: Option<f64>,
    measured_fps: Option<f64>,
    refresh: Option<f64>,
    drops: Option<i64>,
    av_ms: Option<f64>,
    engine: &'static str,
}

impl Evidence {
    fn read(p: &Player, platform: Platform) -> Self {
        Self {
            capabilities: p.filters.caps,
            vendor: platform.vendor,
            decoded: p.decoded_size(),
            filtered: p.filtered_size(),
            transfer: p.string(c"video-out-params/gamma"),
            primaries: p.string(c"video-out-params/primaries"),
            target: p.string(c"video-target-params/gamma"),
            source_fps: p.state.details.fps,
            measured_fps: p.number(c"estimated-vf-fps").filter(|f| *f > 0.),
            refresh: platform.refresh,
            drops: p.state.details.dropped.map(|n| {
                n.saturating_add(p.integer(c"decoder-frame-drop-count").unwrap_or_default())
            }),
            av_ms: p.number(c"avsync").map(|s| s * 1000.),
            ..Self::default()
        }
    }
    fn pq(&self) -> bool {
        self.transfer.as_deref() == Some("pq") && self.primaries.as_deref() == Some("bt.2020")
    }
}

#[derive(Default)]
pub(super) struct Monitor {
    pub(super) failure: Option<&'static str>,
    display: Option<(u64, Option<usize>)>,
    candidate: Option<(Filter, Instant)>,
    previous: Option<(Instant, f64, Option<i64>)>,
    misses: u8,
    playing: Duration,
}

fn supports_vendor(provider: Provider, vendor: Option<u32>) -> bool {
    match provider {
        Provider::Nvidia | Provider::Hdr => vendor == Some(0x10de),
        Provider::Intel => vendor == Some(0x8086),
        Provider::Motion => vendor == Some(0x1002),
        Provider::Standard => vendor.is_some(),
        Provider::Off => false,
    }
}

fn eligible(
    p: &Player,
    platform: Platform,
    target: &Presentation,
    report: &mut Report,
) -> Result<Filter, &'static str> {
    let kind = report.requested.provider;
    let data = &mut report.provider;
    let v = &p.state.details;
    let source = data
        .decoded
        .filter(|s| s.iter().all(|n| (1..=8192).contains(n)))
        .ok_or("Waiting for decoded video up to 8192 pixels per axis.")?;
    let fit = report.output.ok_or("Waiting for the fitted video area.")?;
    report.frame_ms = super::enhancement::interval(v.fps, v.speed);
    if !p.state.has_video
        || !matches!(
            v.transfer.as_deref(),
            Some("bt.1886" | "srgb" | "bt.709" | "gamma2.2" | "gamma2.4")
        )
        || !matches!(
            v.primaries.as_deref(),
            Some("bt.709" | "bt.601-525" | "bt.601-625")
        )
        || p.flag(c"video-frame-info/interlaced") != Some(false)
        || p.flag(c"deinterlace-active") != Some(false)
        || v.depth != Some(8)
        || target.hdr_output
    {
        return Err(
            "Requires known progressive 8-bit SDR. Source mapping and deinterlacing retained.",
        );
    }
    if p.string(c"current-vo").as_deref() != Some("gpu-next")
        || p.string(c"current-gpu-context").as_deref() != Some("d3d11")
    {
        return Err("The Windows gpu-next D3D11 renderer is required.");
    }
    if platform.battery {
        return Err("Connect AC power to test video processing.");
    }
    let mut next = Filter {
        provider: kind,
        source,
        ..Filter::OFF
    };
    let format = p.pixel_info().0;
    if kind == Provider::Motion {
        let rate = data
            .source_fps
            .and_then(Rate::double)
            .ok_or("Use a constant 23.976, 24, 25, 29.97 or 30 fps clip.")?;
        next.rate = Some(rate);
        data.target_fps = Some(rate.hz());
        report.frame_ms = Some(1000. / rate.hz());
        if (v.speed - 1.).abs() > 0.001 || !platform.refresh.is_some_and(|hz| hz + 0.1 >= rate.hz())
        {
            return Err(
                "Motion requires normal speed and a display fast enough for twice the frame rate.",
            );
        }
        if v.seeking || v.buffering {
            return Err("Waiting for stable playback after a discontinuity.");
        }
        next.cpu = target.decoder == Decoder::Sw;
        if next.cpu {
            if !data.capabilities.minterpolate {
                return Err("This mpv build lacks lavfi or FFmpeg minterpolate.");
            }
            if !p.state.decoder_known
                || format.as_deref() != Some("yuv420p")
                || p.state.decoder.is_some()
                || source[0] > 640
                || source[1] > 360
                || source[0] < 32
                || source[1] < 32
            {
                return Err(
                    "CPU motion requires software-decoded YUV420P between 32×32 and 640×360.",
                );
            }
            data.engine = "FFmpeg MCI · two frames of lookahead";
        } else {
            if !data.capabilities.amf_frc {
                return Err(
                    "No AMF FRC in this build. For small clips select software decoding to test CPU motion.",
                );
            }
            if source[0] > 1920 || source[1] > 1080 {
                return Err("AMF motion is limited to 1920×1080 in this test.");
            }
            data.engine = "AMD AMF FRC";
        }
    } else {
        if !data.capabilities.d3d11vpp {
            return Err("The loaded mpv build does not list d3d11vpp.");
        }
        data.engine = "D3D11 video processor";
        if kind == Provider::Hdr {
            if !platform.hdr_ready {
                return Err(
                    "Needs one confirmed HDR display with Windows HDR on and Stage 3 PQ output allowed.",
                );
            }
        } else {
            let crop = [
                p.integer(c"video-params/crop-w").unwrap_or(source[0]),
                p.integer(c"video-params/crop-h").unwrap_or(source[1]),
            ];
            next.milli = enlargement(
                source,
                crop,
                p.integer(c"video-params/rotate").unwrap_or_default(),
                fit,
            )
            .ok_or("Enlarge the window. Both fitted axes must exceed the visible source.")?;
            data.factor = Some(next.milli as f64 / 1000.);
        }
    }
    if !next.cpu {
        if !supports_vendor(kind, platform.vendor) {
            return Err(if kind == Provider::Motion {
                "Needs a matched AMD renderer. For clips up to 640×360 choose software decoding for CPU motion."
            } else {
                "No matching active D3D11 device confirmed. Check the GPU in use."
            });
        }
        if target.decoder == Decoder::Sw
            || p.state.decoder.as_deref() != Some("d3d11va")
            || format.as_deref() != Some("nv12")
        {
            return Err("Requires direct D3D11VA decoding with NV12 input.");
        }
    }
    let dst = next.size(source);
    let pixels = |s: [i64; 2]| (s[0] * s[1]) as u64;
    // Conservative working set reservation for decoded, processor and VO surfaces.
    report.estimate_mib =
        ((pixels(source) * 8 + pixels(dst) * 6 + pixels(fit) * 2) * 8).div_ceil(1024 * 1024);
    if report.estimate_mib > platform.available_mib() {
        return Err("Insufficient GPU memory headroom. Try a smaller video or window.");
    }
    Ok(next)
}

impl Monitor {
    pub(super) fn plan(
        &mut self,
        p: &Player,
        platform: Platform,
        target: &mut Presentation,
        report: &mut Report,
    ) {
        report.output = p.geometry().map(|[_, _, w, h]| [w, h]);
        report.provider = Evidence::read(p, platform);
        let session = &p.filters;
        self.failure = self.failure.or(session.failure);
        if p.device_lost {
            self.failure = Some("Video device lost. Reopen the file before retrying.");
        }
        if self
            .display
            .replace(platform.display)
            .is_some_and(|d| d != platform.display)
        {
            self.candidate = None;
            self.previous = None;
            report.status = "Requested";
            report.reason = "Rechecking the new display.";
            return;
        }
        let choice = eligible(p, platform, target, report);
        if let Some(reason) = self.failure {
            report.status = "Failed";
            report.reason = reason;
            return;
        }
        let next = match choice {
            Err(reason) => {
                self.previous = None;
                self.candidate = None;
                report.status = "Unavailable";
                report.reason = reason;
                return;
            }
            Ok(f) => f,
        };
        let now = Instant::now();
        let data = &report.provider;
        let active = session.active == next;
        if self.candidate.is_none_or(|(filter, _)| filter != next) {
            self.candidate = Some((next, now));
            self.previous = None;
            self.misses = 0;
            self.playing = Duration::ZERO;
        }
        report.status = "Requested";
        if !active {
            let cadence_ok = next.rate.is_none_or(|r| {
                !p.state.paused
                    && data
                        .measured_fps
                        .is_some_and(|v| (v - r.hz() / 2.).abs() < 0.15)
            });
            if !cadence_ok {
                self.candidate = None;
                report.reason = "Play a steady constant-rate clip to measure source timing.";
                return;
            }
            if self.candidate.is_some_and(|(_, t)| {
                t.elapsed() < Duration::from_millis(if next.rate.is_some() { 800 } else { 300 })
            }) {
                report.reason = "Waiting for stable size and timing.";
                return;
            }
            target.filter = next;
            return;
        }
        let age = session.started.map(|t| t.elapsed()).unwrap_or_default();
        let scaled = data.filtered == data.decoded.map(|s| next.size(s));
        if next.provider == Provider::Hdr && session.accepted && data.pq() {
            target.hdr_output = true;
            target.peak_nits = platform.hdr_peak;
        }
        if age >= TRACE
            && ((next.scaling() && !scaled)
                || (next.provider == Provider::Hdr && !target.hdr_output))
        {
            self.failure =
                Some("Post-filter dimensions or the negotiated HDR signal could not be confirmed.");
        }
        if p.state.paused || p.state.details.seeking || p.state.details.buffering {
            self.previous = None;
            self.misses = 0;
        } else if self
            .previous
            .is_none_or(|(t, _, _)| t.elapsed() >= Duration::from_millis(500))
        {
            if let Some((t, pos, drops)) = self.previous {
                let elapsed = t.elapsed().as_secs_f64();
                let progress = p.state.position - pos;
                let drift = data.av_ms.is_some_and(|ms| ms.abs() > 100.);
                let skipping = data
                    .drops
                    .zip(drops)
                    .is_some_and(|(a, b)| a.saturating_sub(b) >= 2);
                let slow = next.rate.is_some() && progress < elapsed * 0.85;
                self.playing += t.elapsed();
                let timing = self.playing >= TRACE
                    && next.rate.is_some_and(|r| {
                        data.measured_fps.is_none_or(|f| (f - r.hz()).abs() > 0.5)
                    });
                self.misses = if drift || skipping || slow || timing {
                    self.misses.saturating_add(1)
                } else {
                    0
                };
                if self.misses >= 2 {
                    self.failure = Some(if drift {
                        "A/V drift exceeded 100 ms. Returned to the original timing."
                    } else if skipping {
                        "Repeated frame drops. Try a smaller video or window."
                    } else if slow {
                        "Processing missed playback deadlines. Try a smaller video."
                    } else {
                        "Post-filter timing did not settle at twice the source rate."
                    });
                }
            }
            self.previous = Some((now, p.state.position, data.drops));
        }
        if let Some(reason) = self.failure {
            target.hdr_output = false;
            target.peak_nits = None;
            report.status = "Failed";
            report.reason = reason;
            return;
        }
        target.filter = next;
        report.order.push(data.engine.to_string());
        if session.accepted {
            report.status = "Driver accepted";
            report.reason =
                "Extension accepted. Visual effect and physical display output remain unverified.";
        } else if age >= TRACE {
            report.status = "Unknown";
            report.reason = if next.rate.is_some() {
                "Estimated frame rate cannot establish which frames were generated."
            } else if next.provider == Provider::Standard {
                "Standard scaling dimensions confirmed. No vendor extension requested."
            } else {
                "Output size confirmed. No positive vendor extension message."
            };
        }
    }
}

#[cfg(test)]
mod tests;
