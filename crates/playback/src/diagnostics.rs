//! Low-frequency, opt-in samples. Only read named properties, never raw paths
//! or the full mpv option list (which may include stream credentials).
use super::Player;
use serde::Serialize;
use std::collections::BTreeMap;

#[derive(Default, Clone, Serialize)]
pub(super) struct AudioEvents {
    pub writes: u64,
    pub origin: &'static str,
    pub reconfigs: u64,
    pub underruns: u64,
}
type Fields = BTreeMap<&'static str, String>;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Diagnostics {
    generation: u64,
    pub(super) audio: Fields,
    events: AudioEvents,
    pub(super) info: Fields,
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

    pub fn diagnostics(&self, inspect: bool) -> Diagnostics {
        let (pixel_format, bit_depth) = self.pixel_info();
        let fields = |names: &[&'static str]| -> Fields {
            names
                .iter()
                .filter_map(|&key| {
                    let value = self.string(&std::ffi::CString::new(key).ok()?)?;
                    Some((
                        key,
                        value
                            .chars()
                            .filter(|c| !c.is_control())
                            .take(160)
                            .collect(),
                    ))
                })
                .collect()
        };
        let mut audio = fields(&[
            "current-ao",
            "audio-device",
            "audio-exclusive",
            "volume",
            "mute",
            "volume-gain",
            "volume-max",
            "aid",
            "video-sync",
            "audio-pitch-correction",
            "speed",
            "audio-params/channels",
            "audio-params/samplerate",
            "audio-params/format",
            "audio-out-params/channels",
            "audio-out-params/samplerate",
            "audio-out-params/format",
            "af",
            "replaygain",
            "ad-lavc-ac3drc",
            "audio-delay",
            "audio-speed-correction",
            "audio-bitrate",
        ]);
        if audio.get("current-ao").is_some_and(|v| v == "wasapi")
            && self.flag(c"audio-exclusive") == Some(false)
        {
            audio.extend(fields(&["ao-volume", "ao-mute"]));
        }
        let info = if inspect {
            fields(&[
                "file-format",
                "file-size",
                "track-list/count",
                "chapter-list/count",
                "metadata/title",
                "metadata/artist",
                "metadata/encoder",
                "metadata/creation_time",
                "metadata/writing_application",
                "metadata/writing_library",
                "metadata/replaygain_track_gain",
                "metadata/R128_TRACK_GAIN",
                "current-tracks/video/codec",
                "current-tracks/video/codec-level",
                "current-tracks/video/demux-bitrate",
                "video-bitrate",
                "video-dec-params/w",
                "video-dec-params/h",
                "dwidth",
                "dheight",
                "video-params/aspect",
                "video-params/par",
                "video-params/rotate",
                "video-params/colormatrix",
                "video-params/colorlevels",
                "video-frame-info/interlaced",
                "video-params/min-luma",
                "video-params/max-luma",
                "video-params/max-cll",
                "video-params/max-fall",
                "estimated-vf-fps",
                "current-tracks/video/metadata/ENCODER",
                "current-tracks/video/demux-w",
                "current-tracks/video/demux-h",
                "current-tracks/video/dolby-vision-profile",
                "current-tracks/video/dolby-vision-level",
                "current-tracks/video/codec-desc",
                "current-tracks/video/metadata/BPS",
                "video-params/scene-avg",
                "video-params/prim-red-x",
                "video-params/prim-red-y",
                "video-params/prim-green-x",
                "video-params/prim-green-y",
                "video-params/prim-blue-x",
                "video-params/prim-blue-y",
                "video-params/prim-white-x",
                "video-params/prim-white-y",
            ])
        } else {
            Fields::new()
        };
        Diagnostics {
            audio,
            events: self.audio_events.clone(),
            info,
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
