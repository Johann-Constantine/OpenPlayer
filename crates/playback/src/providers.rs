//! Optional pre-VO processing. Only the planner can construct a nonempty
//! Filter. Never accept a filter string, graph, label or rate through IPC.
use super::{
    Decoder, Error, Player, Presentation,
    effects::Provider,
    enhancement::{Platform, Report},
    motion::{Engine, Processing, Protection, Rate},
};
use serde::Serialize;
use std::time::{Duration, Instant};

const LABEL: &str = "@openplayer-v4";
const TRACE: Duration = Duration::from_secs(3);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Filter {
    provider: Provider,
    // A source transition must renegotiate extension evidence and reset motion
    // even when the provider and nominal scaling factor are unchanged.
    source: [i64; 2],
    milli: u32,
    input_rate: Option<Rate>,
    rate: Option<Rate>,
    cpu: bool,
    script: Option<Rate>,
    mvtools: bool,
    nvof: bool,
    device: u8,
    working: Option<[i64; 2]>,
    download: bool,
    nv12: bool,
    quality: bool,
    threshold: u8,
    p010: bool,
}

impl Default for Filter {
    fn default() -> Self {
        Self::OFF
    }
}

impl Filter {
    pub(crate) const OFF: Self = Self {
        provider: Provider::Off,
        source: [0; 2],
        milli: 0,
        input_rate: None,
        rate: None,
        cpu: false,
        script: None,
        mvtools: false,
        nvof: false,
        working: None,
        download: false,
        nv12: false,
        device: 0,
        quality: false,
        threshold: 10,
        p010: false,
    };

    // estimated-vf-fps measures output while Motion runs. A replacement on
    // the same qualified input must not wait for it to match the source again.
    pub(super) fn same_motion_input(self, next: Self) -> bool {
        self.input_rate.is_some()
            && self.input_rate == next.input_rate
            && self.source == next.source
            && self.download == next.download
            && self.cpu == next.cpu
            && self.nv12 == next.nv12
            && self.p010 == next.p010
    }

    pub fn provider(self) -> Provider {
        self.provider
    }
    pub(super) fn scaling(self) -> bool {
        matches!(
            self.provider,
            Provider::Standard | Provider::Nvidia | Provider::Intel | Provider::NvidiaHdr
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
            Provider::Motion if self.script.is_some() => return None,
            Provider::Motion if self.cpu => {
                let Rate(n, d) = self.rate?;
                let quality = if self.quality {
                    "me=epzs:mc_mode=aobmc:vsbmc=1"
                } else {
                    "me=hexbs:mc_mode=obmc"
                };
                let mut graph = vec![];
                if self.download {
                    graph.push("hwdownload".to_owned());
                    graph.push(
                        if self.p010 {
                            "format=p010le"
                        } else {
                            "format=nv12"
                        }
                        .into(),
                    );
                }
                if let Some([w, h]) = self.working.filter(|size| *size != self.source) {
                    graph.push(format!("scale={w}:{h}:flags=fast_bilinear"));
                }
                if self.nv12 || self.p010 {
                    graph.push("format=yuv420p".into());
                }
                graph.push(format!(
                    "minterpolate=fps={n}/{d}:mi_mode=mci:scd=fdiff:scd_threshold={}:{quality}",
                    self.threshold
                ));
                format!("lavfi=[{}]", graph.join(","))
            }
            Provider::Motion => {
                let search = if self.quality {
                    "native"
                } else {
                    "performance"
                };
                format!("amf_frc=profile=high:mv-search={search}:fallback=no:future-frame=no")
            }
            mode => {
                let mode = match mode {
                    Provider::Nvidia | Provider::NvidiaHdr => "nvidia",
                    Provider::Intel => "intel",
                    _ => "standard",
                };
                format!(
                    "d3d11vpp=scale={}.{:03}:scaling-mode={mode}{}",
                    self.milli / 1000,
                    self.milli % 1000,
                    if self.provider.hdr() {
                        ":nvidia-true-hdr=yes"
                    } else if self.p010 {
                        ":format=p010"
                    } else {
                        ""
                    }
                )
            }
        };
        Some(format!("{LABEL}:{options}"))
    }
    pub(super) fn size(self, source: [i64; 2]) -> [i64; 2] {
        if !self.scaling() {
            return self.working.unwrap_or(source);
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
pub(super) struct Capabilities {
    pub(super) d3d11vpp: bool,
    pub(super) amf_frc: bool,
    pub(super) minterpolate: bool,
    pub(super) vapoursynth: bool,
}
impl Capabilities {
    fn read(names: &str) -> Self {
        let has = |name| names.split(',').any(|s| s.trim() == name);
        Self {
            d3d11vpp: has("d3d11vpp"),
            vapoursynth: has("vapoursynth"),
            amf_frc: has("amf_frc"),
            minterpolate: has("lavfi") && has("minterpolate"),
        }
    }
}

#[derive(Default)]
pub(super) struct Session {
    pub(super) caps: Capabilities,
    luid: Option<u64>,
    pci: Option<(u32, u32)>,
    trace_until: Option<Instant>,
    pub(super) active: Filter,
    owned: bool,
    started: Option<Instant>,
    accepted: bool,
    hdr_ack: bool,
    sr_ack: bool,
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
        if matches!(prefix, b"vo/gpu-next/d3d11" | b"vo/gpu-next/libplacebo") {
            if let Some(raw) = text.strip_prefix("Device ID:") {
                let pci = raw
                    .split_whitespace()
                    .next()
                    .and_then(|id| id.split_once(':'))
                    .and_then(|(v, d)| {
                        Some((
                            u32::from_str_radix(v, 16).ok()?,
                            u32::from_str_radix(d, 16).ok()?,
                        ))
                    });
                if self.pci.is_some() && self.pci != pci {
                    self.fail("Renderer device changed. Retry on the new GPU.");
                    self.luid = None;
                }
                self.pci = pci;
            }
            if let Some(raw) = text.strip_prefix("LUID:") {
                let s = raw.trim();
                let luid = (s.len() == 16)
                    .then(|| u64::from_str_radix(s, 16).ok())
                    .flatten();
                if self.luid.is_some() && self.luid != luid {
                    self.fail("D3D11 adapter changed. Retry on the new device.");
                }
                self.luid = luid;
                if luid.is_none() {
                    self.pci = None;
                }
            }
        }
        if self.active == Filter::OFF {
            return;
        }
        if prefix == b"vf" && text.starts_with("Disabling filter openplayer-v4 ") {
            self.fail("mpv disabled the video filter during playback.");
        }
        if prefix == b"vapoursynth"
            && self.active.script.is_some()
            && (text.contains("failed") || text.contains("Failed") || text.contains("Could not"))
        {
            self.fail(if text.contains("Missing SCDetect") {
                "RIFE requires the VapourSynth misc.SCDetect plugin."
            } else if text.contains("Missing RIFE") {
                "Install the trusted RIFE NCNN Vulkan plugin with authorized model 23."
            } else if text.contains("Missing MVTools") {
                "MVTools registration missing. Repair the VapourSynth host and restart."
            } else if text.contains("Missing NVOF") {
                "Install or repair the NVIDIA Optical Flow plugin and restart."
            } else if self.active.nvof {
                "NVOF failed. Check the CUDA device, NVIDIA driver and open-svpflow API 4 plugin."
            } else if self.active.mvtools {
                "VapourSynth or MVTools failed. Check the API 4 plugin and format."
            } else {
                "VapourSynth or RIFE failed. Check VSScript, SCDetect, model 23 and Vulkan."
            });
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
        let kind = self.active.provider;
        if self.trace_until.is_some_and(|end| Instant::now() < end) {
            self.sr_ack |= match kind {
                Provider::Nvidia | Provider::NvidiaHdr => {
                    text == "NVIDIA RTX Super Resolution enabled."
                }
                Provider::Intel => text == "Intel Video Super Resolution enabled.",
                _ => false,
            };
            self.hdr_ack |= kind.hdr() && text == "NVIDIA RTX Video HDR enabled.";
            self.accepted = match kind {
                Provider::NvidiaHdr => self.sr_ack && self.hdr_ack,
                Provider::Hdr => self.hdr_ack,
                _ => self.sr_ack,
            };
        }
        if text.starts_with("Failed to enable ")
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
    pub fn supports_mci(&self) -> bool {
        self.filters.caps.minterpolate
    }
    pub fn renderer_pci(&self) -> Option<(u32, u32)> {
        self.filters.pci
    }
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
            self.filters.pci = None;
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
    pub(super) fn probe_mv_filter(&mut self) -> Result<(), Error> {
        self.apply_filter(Filter {
            provider: Provider::Motion,
            rate: Some(Rate(48, 1)),
            script: Some(Rate(24, 1)),
            cpu: true,
            source: [320, 180],
            working: Some([320, 180]),
            threshold: 10,
            mvtools: true,
            ..Filter::OFF
        })
    }
    pub(super) fn apply_filter(&mut self, next: Filter) -> Result<(), Error> {
        if self.filters.active == next && self.filters.owned == (next != Filter::OFF) {
            return Ok(());
        }
        let spec = if let Some(Rate(n, d)) = next.script {
            let Rate(t, u) = next.rate.ok_or(Error::InvalidValue)?;
            let [w, h] = next.working.ok_or(Error::InvalidValue)?;
            let path = self.managed.directory()?.join("openplayer-motion.vpy");
            let script = include_bytes!("motion.vpy");
            if !path.exists() {
                use std::io::Write;
                std::fs::File::create_new(&path)?.write_all(script)?;
            }
            if std::fs::read(&path)? != script {
                return Err(Error::InvalidValue);
            }
            let file = path.to_str().ok_or(Error::InvalidPath)?;
            // mpv byte-length quoting protects drive letters and separators.
            Some(format!(
                "{LABEL}:vapoursynth=file=%{}%{file}:buffered-frames=6:concurrent-frames=1:user-data={n}_{d}_{t}_{u}_{}_{w}_{h}_{}_{}_{}",
                file.len(),
                next.threshold,
                next.device,
                if next.nvof { 2 } else { u8::from(next.mvtools) },
                u8::from(next.quality)
            ))
        } else {
            next.spec()
        };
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
        self.filters.hdr_ack = false;
        self.filters.sr_ack = false;
        self.filters.started = None;
        if let Some(spec) = spec {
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
    pub gpu_motion: bool,
    pub external_opt_in: [bool; 3],
    input_format: Option<String>,
    pub status: &'static str,
    pub reason: &'static str,
    surface: Option<String>,
    depth: Option<i64>,
    target_depth: Option<i64>,
    matrix: Option<String>,
    range: Option<String>,
    delayed: Option<i64>,
    pub render_ms: Option<f64>,
    wall_estimate: Option<f64>,
    driver_accepted: bool,
    hdr_ack: bool,
    sr_ack: bool,
    vendor: Option<u32>,
    decoded: Option<[i64; 2]>,
    filtered: Option<[i64; 2]>,
    transfer: Option<String>,
    primaries: Option<String>,
    target: Option<String>,
    factor: Option<f64>,
    source_fps: Option<f64>,
    target_fps: Option<f64>,
    pub measured_fps: Option<f64>,
    refresh: Option<f64>,
    pub drops: Option<i64>,
    pub av_ms: Option<f64>,
    engine: &'static str,
    working: Option<[i64; 2]>,
    pub alternative: bool,
    pub conversion: Option<&'static str>,
    compute: Option<String>,
    deadline_misses: u8,
    wall_fps: Option<f64>,
}

impl Evidence {
    pub(super) fn read(p: &Player, platform: Platform) -> Self {
        if !p.state.has_video {
            return Self {
                capabilities: p.filters.caps,
                gpu_motion: p.display_capable(),
                external_opt_in: [Engine::Nvof, Engine::Mvtools, Engine::Rife]
                    .map(crate::planner::external_enabled),
                vendor: platform.vendor,
                refresh: platform.refresh,
                ..Default::default()
            };
        }
        let surface = p
            .string(c"video-out-params/hw-pixelformat")
            .filter(|x| !x.is_empty() && x != "unknown")
            .or_else(|| p.string(c"video-out-params/pixelformat"));
        let depth = |fmt: Option<&str>| fmt.and_then(crate::diagnostics::component_depth);
        Self {
            capabilities: p.filters.caps,
            gpu_motion: p.display_capable(),
            external_opt_in: [Engine::Nvof, Engine::Mvtools, Engine::Rife]
                .map(crate::planner::external_enabled),
            input_format: p.pixel_info().0,
            depth: depth(surface.as_deref()),
            surface,
            target_depth: depth(p.string(c"video-target-params/pixelformat").as_deref()),
            matrix: p.string(c"video-out-params/colormatrix"),
            range: p.string(c"video-out-params/colorlevels"),
            delayed: p.integer(c"vo-delayed-frame-count"),
            driver_accepted: p.filters.accepted,
            hdr_ack: p.filters.hdr_ack,
            sr_ack: p.filters.sr_ack,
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

#[derive(Default, Clone)]
pub(super) struct Monitor {
    pub(super) failure: Option<&'static str>,
    display: Option<(u64, Option<usize>)>,
    candidate: Option<(Filter, Instant)>,
    previous: Option<(Instant, f64, Option<i64>)>,
    misses: u8,
    playing: Duration,
    disabled: bool,
    recovery: Recovery,
    render_ms: Option<f64>,
    wall_estimate: Option<f64>,
}

/// Monotonic within a request. Waiting, bypass, pause and seeks never promote.
#[derive(Clone, Copy, PartialEq, Default)]
struct Recovery {
    smaller: bool,
    balanced: bool,
    rate: bool,
}
impl Recovery {
    fn step(&mut self, f: Filter, o: Processing, fps: f64) -> Option<&'static str> {
        if f.quality && !self.balanced {
            self.balanced = true;
            Some("Missed deadlines. Using balanced motion compensation.")
        } else if o.auto_rate && f.rate.is_some_and(|r| r.hz() > 2. * fps + 0.01) && !self.rate {
            self.rate = true;
            Some("Missed deadlines. Reducing motion to 2×.")
        } else if o.height == 0
            && o.spatial == crate::motion::Spatial::Smooth
            && !self.smaller
            && (!f.nvof || f.working.is_some_and(|[w, h]| w >= 240 && h >= 192))
            && f.working
                .is_some_and(|size| size.into_iter().all(|x| x >= 100))
        {
            self.smaller = true;
            Some("Missed deadlines. Reducing the motion working size.")
        } else {
            None
        }
    }
}

use crate::compatibility::{compatible_surface, supports_vendor};

fn eligible(
    options: Processing,
    recovery: Recovery,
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
        || target.hdr_output
    {
        report.status = "Unsupported input";
        return Err("Requires known progressive SDR. Source mapping and deinterlacing retained.");
    }
    if p.string(c"current-vo").as_deref() != Some("gpu-next")
        || p.string(c"current-gpu-context").as_deref() != Some("d3d11")
    {
        return Err("The Windows gpu-next D3D11 renderer is required.");
    }

    let mut next = Filter {
        provider: kind,
        source,
        ..Filter::OFF
    };
    let format = p.pixel_info().0;
    if kind == Provider::Motion {
        let fps = data.source_fps.ok_or("Waiting for source timing.")?;
        let mut rate = options.target(fps, platform.refresh, v.speed)?;
        if recovery.rate
            && rate.hz() > 2. * fps
            && let Some(Rate(n, d)) = Rate::source(fps)
        {
            rate = Rate(n * 2, d);
        }
        next.input_rate = Rate::source(fps);
        next.rate = Some(rate);
        let wall = rate.hz() * v.speed;
        data.wall_fps = Some(wall);
        data.target_fps = Some(rate.hz());
        report.frame_ms = Some(1000. / wall);
        if !p.state.decoder_known {
            return Err("Waiting for decoder negotiation.");
        }
        let direct = p.state.decoder.as_deref() == Some("d3d11va");
        let auto_amf = target.decoder != Decoder::Sw
            && direct
            && data.capabilities.amf_frc
            && platform.vendor == Some(0x1002)
            && compatible_surface(kind, format.as_deref(), v.depth)
            && (rate.hz() - 2. * fps).abs() < 0.005
            && source[0] <= 3840
            && source[1] <= 2160;
        next.cpu = match options.engine {
            Engine::Auto if !auto_amf => {
                return Err(
                    "No compatible automatic GPU route for this rate and decoder. Check GPU Motion or try verified NVIDIA Optical Flow in Advanced. FFmpeg CPU requires explicit selection.",
                );
            }
            Engine::Auto => false,
            Engine::Ffmpeg | Engine::Rife | Engine::Mvtools | Engine::Nvof => true,
            Engine::Amf => false,
        };
        if next.cpu {
            if direct && target.decoder == Decoder::Sw {
                return Err("Waiting for software decoder transition.");
            }
            next.threshold = options.threshold;
            let external = matches!(
                options.engine,
                Engine::Rife | Engine::Mvtools | Engine::Nvof
            );
            let working = options.dimensions(source, recovery.smaller);
            let min = if external { 64 } else { 32 };
            if working.iter().any(|n| *n < min) {
                return Err(
                    "Motion working size is too small. Choose a larger processing resolution.",
                );
            }
            next.working = Some(working);
            data.working = Some(working);
            data.compute = Some("CPU".into());
            if external {
                data.alternative = data.capabilities.minterpolate
                    && p.state.decoder.is_none()
                    && format.as_deref() == Some("yuv420p");
                next.mvtools = options.engine == Engine::Mvtools;
                next.nvof = options.engine == Engine::Nvof;
                data.engine = if next.nvof {
                    "NVIDIA Optical Flow · open-svpflow"
                } else if next.mvtools {
                    "MVTools FlowFPS · external CPU"
                } else {
                    "RIFE v4.6 · external Vulkan"
                };
                if !data.capabilities.vapoursynth {
                    return Err("The loaded libmpv lacks the VapourSynth bridge.");
                }
                if next.nvof {
                    if !platform.nvidia_installed {
                        return Err("No local NVIDIA adapter detected. Use MVTools or FFmpeg.");
                    }
                    if working[0] < 160 || working[1] < 128 {
                        return Err("NVOF needs a working frame of at least 160 × 128.");
                    }
                    if !crate::planner::external_enabled(Engine::Nvof) {
                        return Err(
                            "Install the NVIDIA Optical Flow chain in Manage optional components and restart.",
                        );
                    }
                    next.device = options.cuda_device;
                    next.quality = options.quality;
                    data.compute = Some(format!("CUDA #{} requested · unverified", next.device));
                } else if next.mvtools {
                    if !crate::planner::external_enabled(Engine::Mvtools) {
                        return Err(
                            "Install or repair VapourSynth + MVTools in Manage optional components and restart.",
                        );
                    }
                    next.quality = options.quality;
                } else {
                    if !crate::planner::external_enabled(Engine::Rife) {
                        return Err("Needs OPENPLAYER_ENABLE_RIFE=1 with trusted local plugins.");
                    }
                    next.device = options.device;
                    data.compute = Some(if next.device == 0 {
                        "Vulkan default · unverified".into()
                    } else {
                        format!("Vulkan #{} requested · unverified", next.device - 1)
                    });
                    if p.string(c"video-params/colormatrix").as_deref() != Some("bt.709")
                        || p.string(c"video-params/colorlevels").as_deref() != Some("limited")
                        || v.primaries.as_deref() != Some("bt.709")
                    {
                        return Err("RIFE requires limited-range BT.709 SDR.");
                    }
                }
                if p.state.decoder.is_some()
                    || !matches!(
                        format.as_deref(),
                        Some("yuv420p" | "yuv420p10" | "yuv420p10le")
                    )
                    || source.iter().any(|n| n % 2 != 0)
                {
                    return Err(
                        "Choose software decoding and even 8/10-bit planar YUV420 for VapourSynth.",
                    );
                }
                data.alternative = false;
                next.script = Rate::source(fps);
            } else {
                data.engine = "FFmpeg MCI · two frames of lookahead";
                if !data.capabilities.minterpolate {
                    return Err("This mpv build lacks FFmpeg minterpolate.");
                }
                if !matches!(
                    format.as_deref(),
                    Some(
                        "yuv420p"
                            | "yuv422p"
                            | "yuv444p"
                            | "nv12"
                            | "p010"
                            | "p010le"
                            | "yuv420p10le"
                            | "yuv420p10"
                    )
                ) || (p.state.decoder.is_some() && !direct)
                    || (direct && !matches!(format.as_deref(), Some("nv12" | "p010" | "p010le")))
                {
                    return Err(
                        "This source needs a different decoder. Try Software with planar SDR video.",
                    );
                }
                next.download = direct;
                next.nv12 = format.as_deref() == Some("nv12");
                next.p010 = matches!(
                    format.as_deref(),
                    Some("p010" | "p010le" | "yuv420p10le" | "yuv420p10")
                );
                if next.p010 {
                    data.conversion = Some(if direct {
                        "D3D11VA readback and 10-bit SDR to 8-bit conversion for CPU Motion."
                    } else {
                        "CPU Motion converts 10-bit SDR to 8-bit. Use GPU Motion or MVTools to keep precision."
                    });
                } else if direct {
                    data.conversion = Some(
                        "D3D11VA → CPU copy and planar conversion. Software decoding avoids readback.",
                    );
                } else if next.nv12 {
                    data.conversion = Some("NV12 → planar YUV420, same bit depth.");
                }
                next.quality = options.quality;
            }
        } else {
            if !data.capabilities.amf_frc {
                return Err("No AMF FRC in this build. Choose software decoding and FFmpeg.");
            }
            if (rate.hz() - 2. * fps).abs() > 0.005 || source[0] > 3840 || source[1] > 2160 {
                return Err("AMF requires 2× up to 3840×2160.");
            }
            next.quality = options.quality;
            data.compute = Some("AMD D3D11 renderer".into());
            data.engine = "AMD AMF FRC";
        }
    } else {
        if !data.capabilities.d3d11vpp {
            return Err("The loaded mpv build does not list d3d11vpp.");
        }
        data.engine = match kind {
            Provider::Hdr => "D3D11 · RTX HDR",
            Provider::Intel => "D3D11 · Intel VSR",
            Provider::Nvidia => "D3D11 · RTX SR",
            Provider::NvidiaHdr => "D3D11 · RTX SR + HDR",
            _ => "D3D11 · standard",
        };
        if kind.hdr() && !platform.hdr_ready {
            return Err(
                "Needs one confirmed HDR display with Windows HDR on and Stage 3 PQ output allowed.",
            );
        }
        if next.scaling() {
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
            .ok_or("The video already fills or exceeds a fitted axis. Enlarge the window or use restoration instead.")?;
            data.factor = Some(next.milli as f64 / 1000.);
        }
    }
    if !next.cpu {
        if !supports_vendor(kind, platform.vendor) {
            return Err(if kind == Provider::Motion {
                "AMF requires AMD. Select software decoding for FFmpeg or opt-in RIFE."
            } else if matches!(kind, Provider::Nvidia | Provider::Hdr | Provider::NvidiaHdr)
                && platform.nvidia_installed
            {
                match platform.vendor {
                    Some(0x8086) => {
                        "NVIDIA installed, Intel renderer active. Select NVIDIA under Hardware → GPU Management and relaunch."
                    }
                    Some(_) => {
                        "NVIDIA installed, another renderer is active. Select NVIDIA under GPU Management."
                    }
                    None => {
                        "NVIDIA installed, renderer identity unavailable. Rescan GPUs and reopen the file."
                    }
                }
            } else {
                "No matching D3D11 renderer confirmed. Check GPU Management and rescan."
            });
        }
        if target.decoder == Decoder::D3d11va && p.string(c"hwdec").as_deref() != Some("d3d11va") {
            return Err("Waiting for direct D3D11VA decoder transition.");
        }
        if target.decoder == Decoder::Sw || p.state.decoder.as_deref() != Some("d3d11va") {
            return Err(if target.decoder == Decoder::Sw {
                "Software decoding selected. Choose automatic or direct D3D11VA in Hardware Decoding."
            } else if p.state.decoder.is_none() {
                "Software fallback. The renderer did not receive a hardware decoding surface."
            } else {
                "Decoder is copying frames or using another API. Select direct D3D11VA."
            });
        }
        if !compatible_surface(kind, format.as_deref(), v.depth) {
            report.status = "Unsupported input";
            return Err(
                "D3D11 processing requires a direct 8-bit NV12 or 10-bit P010 SDR surface.",
            );
        }
        next.p010 = v.depth == Some(10);
    }
    let dst = next.size(source);
    let pixels = |s: [i64; 2]| (s[0] * s[1]) as u64;
    // Conservative working set reservation for decoded, processor and VO surfaces.
    report.estimate_mib =
        ((pixels(source) * 8 + pixels(dst) * 6 + pixels(fit) * 2) * 8).div_ceil(1024 * 1024);
    if next.script.is_some() && !next.mvtools {
        report.estimate_mib += if next.nvof { 512 } else { 1024 };
    }
    if report.estimate_mib > platform.available_mib() {
        report.status = "Memory protection";
        return Err("Insufficient GPU memory headroom. Try a smaller video or window.");
    }
    let demanding = kind == Provider::NvidiaHdr
        || (next.p010 && kind.hdr())
        || (kind == Provider::Motion
            && !next.cpu
            && (source[0] > 1920 || source[1] > 1080 || next.p010))
        || platform.battery
        || next.script.is_some()
        || next.download
        || (next.cpu
            && (source[0] > 640
                || source[1] > 360
                || next.quality
                || next.rate.is_some_and(|r| r.hz() > 60.)))
        || report.requested.restore
        || report.requested.upscale != crate::effects::Upscale::Off;
    if demanding && !options.permits() {
        report.status = "Confirmation required";
        return Err("High processing load. Confirm in Video enhancements to continue.");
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
        mut options: Processing,
    ) {
        report.output = p.geometry().map(|[_, _, w, h]| [w, h]);
        if self.recovery.balanced || options.spatial == crate::motion::Spatial::Balanced {
            options.quality = false;
        }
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
        report.status = "Unavailable";
        let choice = eligible(options, self.recovery, p, platform, target, report);
        if let Some(reason) = self.failure {
            report.status = if self.disabled {
                "Automatically disabled"
            } else {
                "Failed"
            };
            report.reason = reason;
            return;
        }
        let next = match choice {
            Err(reason) => {
                if report.status == "Memory protection" && session.active != Filter::OFF {
                    self.disabled = true;
                    self.failure = Some(reason);
                    report.status = "Automatically disabled";
                }
                self.previous = None;
                self.candidate = None;
                report.reason = reason;
                return;
            }
            Ok(f) => f,
        };
        let now = Instant::now();
        let data = &mut report.provider;
        let active = session.active == next;
        if !active && next.rate.is_some() && (p.state.details.seeking || p.state.details.buffering)
        {
            report.status = "Suspended";
            report.reason = "Waiting for seek or buffering to finish.";
            return;
        }
        if self.candidate.is_none_or(|(filter, _)| filter != next) {
            self.candidate = Some((next, now));
            self.previous = None;
            self.misses = 0;
            self.playing = Duration::ZERO;
            self.render_ms = None;
            self.wall_estimate = None;
        }
        report.status = "Requested";
        if !active {
            if session.active.same_motion_input(next) {
                target.filter = next;
                report.status = "Initializing";
                return;
            }
            let cadence_ok = next.rate.is_none_or(|_| {
                !p.state.paused
                    && data
                        .measured_fps
                        .is_some_and(|v| (v - data.source_fps.unwrap_or_default()).abs() < 0.15)
            });
            if !cadence_ok {
                self.candidate = None;
                report.reason = "Play a steady constant-rate clip to measure source timing.";
                return;
            }
            if self.candidate.is_some_and(|(_, t)| {
                t.elapsed() < Duration::from_millis(if next.rate.is_some() { 800 } else { 300 })
            }) {
                report.status = "Available";
                report.reason = "Waiting for stable size and timing.";
                return;
            }
            target.filter = next;
            report.status = "Initializing";
            return;
        }
        report.status = "Initializing";
        let age = session.started.map(|t| t.elapsed()).unwrap_or_default();
        let scaled = data.filtered == data.decoded.map(|s| next.size(s));
        if next.provider.hdr() && session.accepted && data.pq() && data.depth == Some(10) && scaled
        {
            target.hdr_output = true;
            target.peak_nits = platform.hdr_peak;
        }
        if next.p010
            && !next.cpu
            && !next.provider.hdr()
            && age >= TRACE
            && (!matches!(data.surface.as_deref(), Some("p010" | "p010le"))
                || data.depth.is_some_and(|d| d != 10)
                || data.transfer != p.state.details.transfer
                || data.primaries != p.state.details.primaries
                || data.matrix != p.string(c"video-params/colormatrix")
                || data.range != p.string(c"video-params/colorlevels"))
        {
            self.failure =
                Some("P010 precision or source color tags were not preserved. Scaling stopped.");
        }
        if age >= TRACE
            && ((next.scaling() && !scaled) || (next.provider.hdr() && !target.hdr_output))
        {
            self.failure =
                Some("Post-filter dimensions or the negotiated HDR signal could not be confirmed.");
        }
        if p.state.paused || p.state.details.seeking || p.state.details.buffering {
            self.previous = None;
            self.wall_estimate = None;
            self.misses = 0;
        } else if self
            .previous
            .is_none_or(|(t, _, _)| t.elapsed() >= Duration::from_millis(500))
        {
            self.render_ms = p.render_sample(false).and_then(|(ms, _)| ms);
            if let Some((t, pos, drops)) = self.previous {
                let elapsed = t.elapsed().as_secs_f64();
                let progress = p.state.position - pos;
                // Advancing media seconds per wall second, in units of filter
                // frames. This cannot count distinct frames or measure scanout.
                self.wall_estimate = data
                    .measured_fps
                    .filter(|_| {
                        next.rate.is_some()
                            && !p.state.seek_pending
                            && elapsed <= 2.
                            && progress >= 0.
                            && progress <= elapsed * p.state.details.speed * 1.2
                    })
                    .map(|hz| hz * progress / elapsed);
                let drift = data.av_ms.is_some_and(|ms| ms.abs() > 100.);
                let skipping = data
                    .drops
                    .zip(drops)
                    .is_some_and(|(a, b)| a.saturating_sub(b) >= 2);
                let slow = next.rate.is_some()
                    && progress >= 0.
                    && progress < elapsed * p.state.details.speed * 0.85;
                self.playing += t.elapsed();
                // estimated-vf-fps includes up to 100 pre-change durations.
                // Let those drain at the actual wall cadence, independently of drop and drift checks.
                let settled = self.playing.as_secs_f64()
                    >= (100. / data.wall_fps.unwrap_or(60.)).max(TRACE.as_secs_f64());
                let timing = settled
                    && next.rate.is_some_and(|r| {
                        data.measured_fps.is_none_or(|f| (f - r.hz()).abs() > 0.5)
                    });
                let over_budget = self
                    .render_ms
                    .zip(report.frame_ms)
                    .is_some_and(|(ms, deadline)| ms > deadline);
                self.misses = if self.playing < Duration::from_secs(1) {
                    0
                } else if drift || skipping || slow || timing || over_budget {
                    self.misses.saturating_add(1)
                } else {
                    0
                };
                if self.misses
                    >= match options.protection {
                        Protection::Automatic => 2,
                        Protection::Warn => 4,
                        Protection::Manual => 6,
                    }
                {
                    if let Some(reason) =
                        self.recovery
                            .step(next, options, data.source_fps.unwrap_or_default())
                    {
                        self.candidate = None;
                        self.previous = None;
                        // Keep the graph until the lower-cost replacement is negotiated.
                        target.filter = next;
                        report.status = "Automatically reduced";
                        report.reason = reason;
                        return;
                    }
                    self.disabled = true;
                    self.failure = Some(if drift {
                        "A/V drift exceeded 100 ms. Returned to the original timing."
                    } else if skipping {
                        "Repeated frame drops. Try a smaller video or window."
                    } else if over_budget {
                        "Measured renderer time exceeded the frame deadline."
                    } else if slow {
                        "Processing missed playback deadlines. Try a smaller video."
                    } else {
                        "Post-filter timing did not settle at the requested rate."
                    });
                }
            }
            self.previous = Some((now, p.state.position, data.drops));
        }
        if let Some(reason) = self.failure {
            target.hdr_output = false;
            target.peak_nits = None;
            report.status = if self.disabled {
                "Automatically disabled"
            } else {
                "Failed"
            };
            report.reason = reason;
            return;
        }
        data.deadline_misses = self.misses;
        data.render_ms = self.render_ms;
        data.wall_estimate = self.wall_estimate;
        target.filter = next;
        report.order.push(data.engine.to_string());
        if next.rate.is_some()
            && (p.state.paused || p.state.details.seeking || p.state.details.buffering)
        {
            report.status = "Suspended";
            report.reason = "Motion is waiting for playback. The installed filter is retained.";
        } else if self.misses > 0 {
            report.status = "Performance warning";
            report.reason = "Frame timing is unstable. Sustained pressure will stop processing.";
        } else if self.recovery != Recovery::default() {
            report.status = "Automatically reduced";
            report.reason = "Reduced motion work until retry. See working size and target rate.";
        } else if session.accepted
            && (if next.provider.hdr() {
                target.hdr_output
            } else {
                next.scaling() && scaled
            })
        {
            report.status = "Requested but unconfirmed";
            report.reason =
                "Extension accepted. Visual effect and physical display output remain unverified.";
        } else if next.rate.is_some()
            && self.playing >= TRACE
            && scaled
            && next
                .rate
                .zip(data.measured_fps)
                .is_some_and(|(r, f)| (r.hz() - f).abs() <= 0.5)
        {
            report.status = "Active";
            report.reason =
                "Filter size and cadence measured. Generated frame identity is unverified.";
        } else if age >= TRACE {
            report.status = if next.provider == Provider::Standard && scaled {
                "Active and confirmed"
            } else {
                "Requested but unconfirmed"
            };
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
