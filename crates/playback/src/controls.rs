use super::{Error, Player, is_local_path};
use serde::{Deserialize, Serialize};
use std::{ffi::CString, path::PathBuf};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Track {
    pub id: i64,
    pub kind: String,
    pub language: String,
    pub title: String,
    codec: String,
    channels: String,
    bitrate: Option<i64>,
    sample_rate: Option<i64>,
    channel_count: Option<i64>,
    pub external: Option<bool>,
    profile: Option<String>,
    track_gain: Option<f64>,
    track_peak: Option<f64>,
    flags: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Chapter {
    time: f64,
    title: String,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Details {
    pub tracks: Vec<Track>,
    chapters: Vec<Chapter>,
    audio_id: Option<i64>,
    pub subtitle_id: Option<i64>,
    pub subtitles_visible: bool,
    audio_delay: f64,
    pub subtitle_delay: f64,
    pub speed: f64,
    pub seekable: bool,
    pub seeking: bool,
    pub buffering: bool,
    pub width: Option<i64>,
    pub height: Option<i64>,
    pub fps: Option<f64>,
    pub transfer: Option<String>,
    pub primaries: Option<String>,
    pub depth: Option<u8>,
    pub codec: Option<String>,
    pub(super) dropped: Option<i64>,
    loop_a: Option<f64>,
    pub(super) loop_b: Option<f64>,
}

impl Details {
    pub fn next_chapter(&self, position: f64) -> Option<f64> {
        self.chapters
            .iter()
            .find(|c| c.time > position + 0.05)
            .map(|c| c.time)
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", tag = "type", content = "value")]
pub enum Control {
    Speed(f64),
    Audio(i64),
    Subtitle(Option<i64>),
    ReplayLine,
    ToggleSubtitles,
    LoadSubtitle(PathBuf),
    AudioDelay(f64),
    SubtitleDelay(f64),
    Frame(i8),
    LoopA(f64),
    LoopB(f64),
    ClearLoop,
    Aspect(Aspect),
    Deinterlace(Deinterlace),
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Aspect {
    Fit,
    Fill,
    Wide,
    Classic,
    Cinema,
    Stretch,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Deinterlace {
    Auto,
    On,
    Off,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Options {
    pub decoder: Decoder,
    pub aspect: Aspect,
    pub deinterlace: Deinterlace,
    pub volume_cap: u16,
    pub audio_language: String,
    pub subtitle_language: String,
    pub font_size: u8,
    pub color: String,
    pub outline: u8,
    pub offset: i16,
    pub custom: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Decoder {
    #[serde(rename = "auto-safe")]
    Auto,
    D3d11va,
    Sw,
}

impl Decoder {
    pub fn mpv(self) -> &'static str {
        match self {
            Self::Auto => "auto-safe",
            Self::D3d11va => "d3d11va",
            Self::Sw => "no",
        }
    }
}

fn bounded(value: f64, min: f64, max: f64) -> Result<String, Error> {
    if !(min..=max).contains(&value) {
        return Err(Error::InvalidValue);
    }
    Ok(value.to_string())
}

fn custom_options(input: &str) -> Result<[i32; 5], Error> {
    let mut values = [0; 5];
    if input.len() > 1024 {
        return Err(Error::InvalidValue);
    }
    for line in input.lines().map(str::trim).filter(|s| !s.is_empty()) {
        let (key, value) = line.split_once('=').ok_or(Error::InvalidValue)?;
        let index = ["brightness", "contrast", "gamma", "saturation", "hue"]
            .iter()
            .position(|name| *name == key.trim())
            .ok_or(Error::InvalidValue)?;
        values[index] = value
            .trim()
            .parse::<i32>()
            .ok()
            .filter(|v| (-100..=100).contains(v))
            .ok_or(Error::InvalidValue)?;
    }
    Ok(values)
}

impl Player {
    pub fn apply_options(&mut self, options: &Options) -> Result<(), Error> {
        let custom = custom_options(&options.custom)?;
        for language in [&options.audio_language, &options.subtitle_language] {
            if language.len() > 128
                || !language
                    .bytes()
                    .all(|b| b.is_ascii_alphabetic() || b",_-".contains(&b))
            {
                return Err(Error::InvalidValue);
            }
        }
        if !(100..=200).contains(&options.volume_cap)
            || !(10..=100).contains(&options.font_size)
            || options.outline > 10
            || !(-50..=50).contains(&options.offset)
            || options.color.len() != 7
            || !options.color.starts_with('#')
            || !options.color[1..].bytes().all(|b| b.is_ascii_hexdigit())
        {
            return Err(Error::InvalidValue);
        }
        // Invalidate the cache on partial failure. A language or volume
        // change must not reinitialize video geometry or decoding.
        let previous = self.applied.take();
        if previous
            .as_ref()
            .is_none_or(|old| old.volume_cap != options.volume_cap)
        {
            self.set(c"volume-max", &options.volume_cap.to_string())?;
            self.volume_cap = f64::from(options.volume_cap);
            if self.number(c"volume").is_some_and(|v| v > self.volume_cap) {
                self.volume_from(self.volume_cap, "limit")?;
            }
        }
        if previous
            .as_ref()
            .is_none_or(|old| old.audio_language != options.audio_language)
        {
            self.set(c"alang", &options.audio_language)?;
        }
        if previous
            .as_ref()
            .is_none_or(|old| old.subtitle_language != options.subtitle_language)
        {
            self.set(c"slang", &options.subtitle_language)?;
        }
        if previous
            .as_ref()
            .is_none_or(|old| old.font_size != options.font_size)
        {
            self.set(c"sub-font-size", &options.font_size.to_string())?;
        }
        if previous
            .as_ref()
            .is_none_or(|old| old.color != options.color)
        {
            self.set(c"sub-color", &options.color)?;
        }
        if previous
            .as_ref()
            .is_none_or(|old| old.outline != options.outline)
        {
            self.set(c"sub-outline-size", &options.outline.to_string())?;
        }
        if previous
            .as_ref()
            .is_none_or(|old| old.offset != options.offset)
        {
            self.set(c"sub-pos", &(100 - options.offset).to_string())?;
        }
        if previous
            .as_ref()
            .is_none_or(|old| old.aspect != options.aspect)
        {
            self.aspect(&options.aspect)?;
        }
        if previous
            .as_ref()
            .is_none_or(|old| old.deinterlace != options.deinterlace)
        {
            self.deinterlace(&options.deinterlace)?;
        }
        if previous
            .as_ref()
            .is_none_or(|old| old.custom != options.custom)
        {
            for (key, value) in [c"brightness", c"contrast", c"gamma", c"saturation", c"hue"]
                .into_iter()
                .zip(custom)
            {
                self.set(key, &value.to_string())?;
            }
        }
        self.applied = Some(options.clone());
        Ok(())
    }

    fn aspect(&self, mode: &Aspect) -> Result<(), Error> {
        self.set(
            c"keepaspect",
            if matches!(mode, Aspect::Stretch) {
                "no"
            } else {
                "yes"
            },
        )?;
        self.set(
            c"panscan",
            if matches!(mode, Aspect::Fill) {
                "1"
            } else {
                "0"
            },
        )?;
        // mpv 0.40 supports "no" but lacks the separate aspect-mode option.
        if self
            .string(c"video-aspect-mode")
            .is_some_and(|mode| mode != "container")
        {
            self.set(c"video-aspect-mode", "container")?;
        }
        self.set(
            c"video-aspect-override",
            match mode {
                Aspect::Wide => "16:9",
                Aspect::Classic => "4:3",
                Aspect::Cinema => "21:9",
                _ => "no",
            },
        )
    }

    fn deinterlace(&self, mode: &Deinterlace) -> Result<(), Error> {
        self.set(
            c"deinterlace",
            match mode {
                Deinterlace::Auto => "auto",
                Deinterlace::On => "yes",
                Deinterlace::Off => "no",
            },
        )
    }

    pub fn screenshot(&mut self, path: &std::path::Path) -> Result<(), Error> {
        self.require_loaded()?;
        if !is_local_path(path) || path.extension().is_none_or(|ext| ext != "png") || path.exists()
        {
            return Err(Error::InvalidPath);
        }
        self.command(&[
            "screenshot-to-file",
            path.to_str().ok_or(Error::InvalidPath)?,
            "subtitles",
        ])
    }

    pub fn control(&mut self, control: Control) -> Result<(), Error> {
        match control {
            Control::Aspect(mode) => {
                self.applied = None;
                return self.aspect(&mode);
            }
            Control::Deinterlace(mode) => {
                self.applied = None;
                return self.deinterlace(&mode);
            }
            Control::Speed(value) => return self.set(c"speed", &bounded(value, 0.25, 4.)?),
            _ => self.require_loaded()?,
        }
        match control {
            Control::Audio(id) if id > 0 => self.set(c"aid", &id.to_string()),
            Control::Subtitle(id) => {
                // Off clears mpv's sid. Remember the actual selection for this file,
                // even if it was selected automatically or by sub-add.
                if id.is_none()
                    && let Some(current) = self.integer(c"sid").filter(|id| *id > 0)
                {
                    self.previous_subtitle = Some(current);
                }
                self.set(c"sid", &id.map_or_else(|| "no".into(), |v| v.to_string()))?;
                self.set(c"sub-visibility", if id.is_some() { "yes" } else { "no" })
            }
            Control::ReplayLine => {
                if self.integer(c"sid").is_none() {
                    return Err(Error::NoSubtitle);
                }
                // Use the active primary event, or the previous event in a dialogue gap.
                let offset = if self.number(c"sub-start").is_some() {
                    "0"
                } else {
                    "-1"
                };
                self.command(&["sub-seek", offset])
            }
            Control::ToggleSubtitles => {
                if self.integer(c"sid").is_none() {
                    let secondary = self.integer(c"secondary-sid");
                    let track = self
                        .state
                        .details
                        .tracks
                        .iter()
                        .filter(|track| track.kind == "sub" && Some(track.id) != secondary)
                        .min_by_key(|track| Some(track.id) != self.previous_subtitle)
                        .ok_or(Error::NoSubtitle)?;
                    self.set(c"sid", &track.id.to_string())?;
                    self.set(c"sub-visibility", "yes")
                } else {
                    self.command(&["cycle", "sub-visibility"])
                }
            }
            Control::LoadSubtitle(path) => {
                if !is_local_path(&path) || !path.is_file() {
                    return Err(Error::InvalidPath);
                }
                let path = path.canonicalize()?;
                let extension = path
                    .extension()
                    .and_then(|v| v.to_str())
                    .unwrap_or("")
                    .to_ascii_lowercase();
                if !is_local_path(&path)
                    || !matches!(extension.as_str(), "ass" | "ssa" | "srt" | "vtt")
                {
                    return Err(Error::InvalidPath);
                }
                self.command(&[
                    "sub-add",
                    path.to_str().ok_or(Error::InvalidPath)?,
                    "select",
                ])?;
                self.set(c"sub-visibility", "yes")?;
                self.metadata_dirty = true;
                Ok(())
            }
            Control::AudioDelay(delay) => self.set(c"audio-delay", &bounded(delay, -3600., 3600.)?),
            Control::SubtitleDelay(delay) => {
                self.set(c"sub-delay", &bounded(delay, -3600., 3600.)?)
            }
            Control::Frame(direction) if self.flag(c"pause") == Some(true) => {
                self.command(&[if direction < 0 {
                    "frame-back-step"
                } else {
                    "frame-step"
                }])
            }
            Control::LoopA(start) => {
                let value = bounded(start, 0., self.number(c"duration").unwrap_or(0.))?;
                self.set(c"ab-loop-b", "no")?;
                self.set(c"ab-loop-a", &value)
            }
            Control::LoopB(end)
                if self
                    .loop_time(c"ab-loop-a")
                    .is_some_and(|start| end > start) =>
            {
                self.set(
                    c"ab-loop-b",
                    &bounded(end, 0., self.number(c"duration").unwrap_or(0.))?,
                )
            }
            Control::ClearLoop => self.clear_loop(),
            _ => Err(Error::InvalidValue),
        }
    }

    pub(super) fn clear_loop(&self) -> Result<(), Error> {
        self.set(c"ab-loop-a", "no")?;
        self.set(c"ab-loop-b", "no")
    }

    fn loop_time(&self, key: &std::ffi::CStr) -> Option<f64> {
        self.string(key)?
            .parse::<f64>()
            .ok()
            .filter(|v| v.is_finite())
    }

    pub(super) fn integer(&self, name: &std::ffi::CStr) -> Option<i64> {
        self.property::<i64>(name, 4)
    }

    pub(super) fn refresh_details(&mut self) {
        let count = self.integer(c"track-list/count").unwrap_or(0).clamp(0, 512);
        let chapters = self
            .integer(c"chapter-list/count")
            .unwrap_or(0)
            .clamp(0, 4096);
        if self.metadata_dirty || self.counts != (count, chapters) {
            self.state.details.tracks = (0..count)
                .filter_map(|i| {
                    let key =
                        |field: &str| CString::new(format!("track-list/{i}/{field}")).unwrap();
                    let get = |field| self.string(&key(field)).unwrap_or_default();
                    let kind = get("type");
                    if !matches!(kind.as_str(), "audio" | "sub") {
                        return None;
                    }
                    let flags = [
                        "default",
                        "forced",
                        "hearing-impaired",
                        "visual-impaired",
                        "commentary",
                    ]
                    .into_iter()
                    .filter(|field| self.flag(&key(field)) == Some(true))
                    .map(|flag| {
                        if flag == "hearing-impaired" {
                            "SDH".into()
                        } else {
                            flag.into()
                        }
                    })
                    .collect();
                    Some(Track {
                        id: self.integer(&key("id"))?,
                        kind,
                        language: get("lang"),
                        title: get("title"),
                        codec: get("codec"),
                        channels: get("demux-channels"),
                        bitrate: self
                            .integer(&key("demux-bitrate"))
                            .filter(|x| *x > 0)
                            .or_else(|| get("metadata/BPS").parse::<i64>().ok().filter(|x| *x > 0)),
                        track_gain: self.number(&key("replaygain-track-gain")),
                        track_peak: self.number(&key("replaygain-track-peak")),
                        sample_rate: self.integer(&key("demux-samplerate")).filter(|x| *x > 0),
                        channel_count: self.integer(&key("demux-channel-count")).filter(|x| *x > 0),
                        external: self.flag(&key("external")),
                        profile: self.string(&key("codec-profile")),
                        flags,
                    })
                })
                .collect();
            self.state.details.chapters = (0..chapters)
                .filter_map(|i| {
                    let key =
                        |field: &str| CString::new(format!("chapter-list/{i}/{field}")).unwrap();
                    Some(Chapter {
                        time: self.number(&key("time"))?,
                        title: self
                            .string(&key("title"))
                            .unwrap_or_else(|| format!("Chapter {}", i + 1)),
                    })
                })
                .collect();
            self.state.details.transfer = self.string(c"video-params/gamma");
            self.state.details.primaries = self.string(c"video-params/primaries");
            self.state.details.depth = self.pixel_info().1.and_then(|v| v.try_into().ok());
            self.metadata_dirty = false;
            self.counts = (count, chapters);
        }
        self.state.details.audio_id = self.integer(c"aid");
        self.state.details.subtitle_id = self.integer(c"sid");
        self.state.details.subtitles_visible = self.flag(c"sub-visibility").unwrap_or(false);
        self.state.details.audio_delay = self.number(c"audio-delay").unwrap_or_default();
        self.state.details.subtitle_delay = self.number(c"sub-delay").unwrap_or_default();
        self.state.details.seekable = self.flag(c"seekable").unwrap_or(false);
        self.state.details.seeking = self.flag(c"seeking").unwrap_or(false);
        self.state.details.buffering = self.flag(c"paused-for-cache").unwrap_or(false);
        self.state.details.width = self.integer(c"width");
        self.state.details.height = self.integer(c"height");
        self.state.details.codec = self.string(c"video-format");
        self.state.details.fps = self.number(c"container-fps");
        self.state.details.dropped = self.integer(c"frame-drop-count");
        self.state.details.loop_a = self.loop_time(c"ab-loop-a");
        self.state.details.loop_b = self.loop_time(c"ab-loop-b");
    }

    pub(super) fn refresh_speed(&mut self) {
        self.state.details.speed = self.number(c"speed").unwrap_or(1.);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_options_and_resets_omitted_adjustments() {
        assert_eq!(
            custom_options("gamma=20\nhue=-10").unwrap(),
            [0, 0, 20, 0, -10]
        );
        assert!(custom_options("load-scripts=yes").is_err());
        assert!(custom_options("contrast=101").is_err());
        assert!(bounded(f64::NAN, 0., 1.).is_err());
    }
}
