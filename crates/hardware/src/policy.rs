use crate::{Display, Hardware};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Profile {
    #[default]
    Balanced,
    HighResolution,
    HighRefresh,
    Compatibility,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Output {
    #[default]
    Auto,
    Sdr,
    Hdr,
}

#[derive(Default, Debug, Clone, Copy, PartialEq)]
pub struct Media<'a> {
    pub size: Option<(u32, u32)>,
    pub fps: Option<f64>,
    pub codec: Option<&'a str>,
    pub depth: Option<u8>,
    pub transfer: Option<&'a str>,
    pub primaries: Option<&'a str>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Plan {
    pub profile: Profile,
    pub high_refresh: bool,
    pub high_resolution: bool,
    pub software: bool,
    pub scaler: &'static str,
    pub hdr: bool,
    pub peak: Option<u32>,
    pub reason: &'static str,
    pub color_reason: &'static str,
    pub decode_hint: &'static str,
}

fn large(w: u32, h: u32) -> bool {
    u64::from(w) * u64::from(h) >= 3840 * 2160
}

impl Hardware {
    pub fn plan(
        &self,
        display: Option<&Display>,
        media: Media<'_>,
        manual_software: bool,
        output: Output,
        battery: bool,
    ) -> Plan {
        // Incomplete enumeration or an unsuccessful optional probe is not
        // evidence against auto-safe. Let mpv negotiate the actual decoder.
        let software = manual_software
            || (!self.graphics.is_empty() && self.graphics.iter().all(|g| g.software));
        let high_refresh = display
            .and_then(|d| d.refresh_hz)
            .is_some_and(|v| (100.0..=1000.).contains(&v));
        let high_resolution = display.is_some_and(|d| large(d.width, d.height));
        let (profile, reason) = if software {
            (
                Profile::Compatibility,
                if manual_software {
                    "Software decoding selected."
                } else {
                    "Only software adapters were reported."
                },
            )
        } else if high_refresh {
            (
                Profile::HighRefresh,
                if high_resolution {
                    "High refresh and 4K or larger. Keeping the original frame rate."
                } else {
                    "Fast display. Keeping the original frame rate."
                },
            )
        } else if high_resolution {
            (Profile::HighResolution, "4K or larger display.")
        } else {
            (Profile::Balanced, "Standard or unknown display mode.")
        };
        let upscaling = display
            .zip(media.size)
            .is_some_and(|(d, (w, h))| w > 0 && h > 0 && d.width > w && d.height > h);
        let heavy =
            media.size.is_some_and(|(w, h)| large(w, h)) || media.fps.is_some_and(|f| f >= 50.);
        let scaler = if software {
            "bilinear"
        } else if high_refresh || heavy || battery {
            "bicubic"
        } else if high_resolution && upscaling {
            "spline36"
        } else {
            "bicubic"
        };

        let hdr_source =
            matches!(media.transfer, Some("pq" | "hlg")) && media.primaries == Some("bt.2020");
        let hdr_ready = display.is_some_and(|d| {
            d.hdr_active == Some(true) && d.hdr_supported != Some(false) && !d.mirrored
        });
        // Do not apply Windows' SDR white gain a second time on an SDR
        // surface. Reject impossible PQ targets below reference white.
        let reported_peak = display.and_then(|d| {
            d.peak_nits
                .filter(|n| (100..=10000).contains(n) && *n >= d.white_nits.unwrap_or(0))
        });
        let hdr = !software
            && hdr_source
            && hdr_ready
            && match output {
                Output::Auto => {
                    reported_peak.is_some()
                        || display.is_some_and(|d| {
                            d.hdr_user == Some(true)
                                && d.hdr_supported == Some(true)
                                && d.color_limited != Some(true)
                                && d.peak_nits.is_none()
                                && d.width > 0
                                && d.height > 0
                        })
                }
                Output::Hdr => true,
                Output::Sdr => false,
            };
        let color_reason = if hdr && reported_peak.is_none() {
            "Windows HDR enabled. Using the renderer’s automatic peak."
        } else if hdr {
            "HDR source and Windows HDR enabled. Requesting PQ."
        } else if output == Output::Hdr {
            "HDR preference saved. Requires HDR video, Windows HDR and a single non-compatibility output."
        } else if hdr_source && hdr_ready && !software && output == Output::Auto {
            "Display peak unavailable or inconsistent. Mapping HDR to SDR."
        } else if hdr_source {
            "Mapping HDR to SDR for this output."
        } else {
            "SDR or incomplete source metadata. Using SDR."
        };
        let peak = if hdr { reported_peak } else { None };
        let decode_hint = self.decode_hint(media);
        Plan {
            profile,
            high_refresh,
            high_resolution,
            software,
            scaler,
            hdr,
            peak,
            reason,
            color_reason,
            decode_hint,
        }
    }

    fn decode_hint(&self, source: Media<'_>) -> &'static str {
        let codec = match source.codec {
            Some("h264") => "H.264",
            Some("hevc") => "HEVC",
            Some("av1") => "AV1",
            Some("vp9") => "VP9",
            Some("mpeg2video") => "MPEG-2",
            Some("vc1") => "VC-1",
            _ => return "No matching probe. mpv checks the stream.",
        };
        let format = match source.depth {
            Some(10) => "P010",
            Some(8) => "NV12",
            _ => return "No matching depth probe. mpv checks the stream.",
        };
        if self
            .graphics
            .iter()
            .filter_map(|g| g.decode.as_ref())
            .flatten()
            .any(|p| {
                p.profile.starts_with(codec)
                    && p.format == format
                    && p.sizes.iter().any(|&[w, h]| source.size == Some((w, h)))
            })
        {
            "A driver lists this codec, depth and size. Check the active decoder for actual use."
        } else {
            "No exact driver sample. mpv checks support and can use software."
        }
    }
}
