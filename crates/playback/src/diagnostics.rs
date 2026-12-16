//! Low-frequency, opt-in samples. Only read named properties, never raw paths
//! or the full mpv option list (which may include stream credentials).
use super::Player;
use serde::Serialize;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Diagnostics {
    generation: u64,
    configured_hwdec: Option<String>,
    renderer: Option<String>,
    backend: Option<String>,
    scaler: Option<String>,
    tone_mapping: Option<String>,
    transfer: Option<String>,
    source_transfer: Option<String>,
    source_primaries: Option<String>,
    target_primaries: Option<String>,
    target_peak: Option<String>,
    vo_transfer: Option<String>,
    vo_primaries: Option<String>,
    context: Option<String>,
    pixel_format: Option<String>,
    bit_depth: Option<i64>,
    codec_profile: Option<String>,
    output_width: Option<i64>,
    output_height: Option<i64>,
    decoder_drops: Option<i64>,
    mistimed: Option<i64>,
    av_sync: Option<f64>,
    cache_seconds: Option<f64>,
    vsync_jitter: Option<f64>,
    measured_refresh: Option<f64>,
}

impl Player {
    pub(super) fn pixel_info(&self) -> (Option<String>, Option<i64>) {
        let pixel_format = self
            .string(c"video-params/hw-pixelformat")
            .filter(|s| !s.is_empty() && s != "unknown")
            .or_else(|| self.string(c"video-params/pixelformat"));
        let bit_depth = self
            .integer(c"video-params/bit-depth")
            .filter(|v| *v > 0)
            .or_else(|| component_depth(pixel_format.as_deref()?));
        (pixel_format, bit_depth)
    }

    pub fn diagnostics(&self) -> Diagnostics {
        let (pixel_format, bit_depth) = self.pixel_info();
        Diagnostics {
            source_primaries: self.string(c"video-params/primaries"),
            target_primaries: self.string(c"target-prim"),
            target_peak: self.string(c"target-peak"),
            vo_transfer: self.string(c"video-target-params/gamma"),
            vo_primaries: self.string(c"video-target-params/primaries"),
            context: self.string(c"current-gpu-context"),
            generation: self.generation(),
            configured_hwdec: self.string(c"hwdec"),
            renderer: self.string(c"current-vo"),
            backend: self.string(c"gpu-api").filter(|s| !s.is_empty()),
            scaler: self.string(c"scale"),
            tone_mapping: self.string(c"tone-mapping"),
            transfer: self.string(c"target-trc"),
            source_transfer: self.string(c"video-params/gamma"),
            pixel_format,
            bit_depth,
            codec_profile: self.string(c"current-tracks/video/codec-profile"),
            output_width: self.integer(c"osd-width").filter(|v| *v > 0),
            output_height: self.integer(c"osd-height").filter(|v| *v > 0),
            decoder_drops: self.integer(c"decoder-frame-drop-count"),
            mistimed: self.integer(c"mistimed-frame-count"),
            av_sync: self.number(c"avsync"),
            cache_seconds: self.number(c"demuxer-cache-duration"),
            vsync_jitter: self.number(c"vsync-jitter"),
            measured_refresh: self.number(c"estimated-display-fps").filter(|v| *v > 0.),
        }
    }
}

// The decoded pixel format describes component precision. Average bits
// per pixel includes chroma subsampling and cannot be used as bit depth.
pub(super) fn component_depth(format: &str) -> Option<i64> {
    let name = format
        .strip_suffix("le")
        .or_else(|| format.strip_suffix("be"))
        .unwrap_or(format);
    match name {
        "nv12" | "nv21" | "yuv420p" | "yuv422p" | "yuv444p" | "rgb24" | "rgba" | "bgra" => Some(8),
        "x2bgr10" | "p010" | "yuv420p10" | "yuv422p10" | "yuv444p10" => Some(10),
        "p012" | "yuv420p12" | "yuv422p12" | "yuv444p12" => Some(12),
        "p016" | "yuv420p16" | "yuv422p16" | "yuv444p16" => Some(16),
        _ => None,
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn known_formats_report_component_precision() {
        assert_eq!(component_depth("p010le"), Some(10));
        assert_eq!(component_depth("yuv420p"), Some(8));
        assert_eq!(component_depth("d3d11"), None);
    }
}
