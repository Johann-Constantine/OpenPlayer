//! On-demand audio and caption controls. The snapshot poll never writes filters.
use super::{Control, Error, Player, is_local_path};
use serde::{Deserialize, Serialize};
use std::{ffi::CString, path::PathBuf};

#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Profile {
    #[default]
    Original,
    Dialogue,
    Voice,
    Night,
    Cinema,
    Music,
    Headphones,
    Bass,
    Custom,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Mix {
    profile: Profile,
    bands: [i8; 5],
    normalize: bool,
    target: i8,
}
impl Default for Mix {
    fn default() -> Self {
        Self {
            profile: Profile::Original,
            bands: [0; 5],
            normalize: false,
            target: -23,
        }
    }
}
impl Mix {
    fn graph(&self) -> Result<String, Error> {
        if !(-30..=-14).contains(&self.target) || self.bands.iter().any(|g| g.unsigned_abs() > 9) {
            return Err(Error::InvalidValue);
        }
        let mut chain = Vec::new();
        let gains = match self.profile {
            Profile::Original => [0; 5],
            Profile::Dialogue => [-3, -2, 1, 4, 0],
            Profile::Voice => [-4, -2, 3, 5, 0],
            Profile::Night => [-4, -2, 1, 2, -2],
            Profile::Cinema => [3, 0, 0, 2, 2],
            Profile::Music => [2, 1, -1, 1, 2],
            Profile::Headphones => [-1, 1, 1, -2, 1],
            Profile::Bass => [5, 2, 0, 0, 0],
            Profile::Custom => self.bands,
        };
        for (hz, db) in [80, 250, 1000, 3000, 8000].into_iter().zip(gains) {
            if db != 0 {
                chain.push(format!("equalizer=f={hz}:t=q:w=1:g={db}"))
            }
        }
        if matches!(self.profile, Profile::Night | Profile::Voice) {
            chain.push(
                "acompressor=threshold=0.1:ratio=2.5:attack=15:release=350:makeup=1.6".into(),
            );
        }
        if self.normalize {
            chain.push(format!(
                "loudnorm=I={}:TP=-1.5:LRA=11:linear=false",
                self.target
            ));
            chain.push("aresample=48000".into());
        } else if !chain.is_empty() {
            chain.push("alimiter=limit=0.86:attack=5:release=100:level=false:latency=true".into());
        }
        Ok(if chain.is_empty() {
            String::new()
        } else {
            format!("lavfi=[{}]", chain.join(","))
        })
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Look {
    font: String,
    bold: bool,
    shadow: u8,
    box_alpha: u8,
    margin: u8,
    spacing: i8,
    align: String,
    primary_scale: f64,
    secondary_scale: f64,
    secondary_pos: u8,
    preserve: bool,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", tag = "type", content = "value")]
pub enum Edit {
    Read,
    Secondary(Option<i64>),
    SecondaryDelay(i32),
    SecondaryVisible(bool),
    Timing { delay: i32, rate: f64 },
    Codepage(String),
    Style(Look),
    Output(String),
    Layout(String),
    Process(Mix),
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    devices: Vec<(String, String)>,
    device: String,
    layout: String,
    rate: Option<i64>,
    channels: Option<String>,
    look: Option<Look>,
    mix: Mix,
    secondary: Option<i64>,
    secondary_delay: f64,
    visible: bool,
    speed: f64,
    codepage: String,
    font: String,
    bold: bool,
    primary_scale: f64,
    secondary_scale: f64,
    secondary_pos: f64,
}
impl Player {
    pub fn studio(&mut self, edit: Edit) -> Result<Report, Error> {
        let devices = self.devices();
        let yes = |v| if v { "yes" } else { "no" };
        match edit {
            Edit::Read => {}
            Edit::Secondary(track) => {
                self.require_loaded()?;
                if let Some(id) = track
                    && (self.integer(c"sid") == Some(id)
                        || !self
                            .state
                            .details
                            .tracks
                            .iter()
                            .any(|t| t.kind == "sub" && t.id == id))
                {
                    return Err(Error::InvalidValue);
                }
                if track.is_some()
                    && self.caption_look.is_none()
                    && self.string(c"secondary-sub-ass-override").is_some()
                {
                    self.set(c"secondary-sub-ass-override", "no")?;
                }
                self.set(
                    c"secondary-sid",
                    &track.map_or_else(|| "no".into(), |id| id.to_string()),
                )?;
                self.set(c"secondary-sub-visibility", yes(track.is_some()))?;
            }
            Edit::SecondaryDelay(ms) if ms.unsigned_abs() <= 3600000 => {
                self.set(c"secondary-sub-delay", &(f64::from(ms) / 1000.).to_string())?
            }
            Edit::SecondaryVisible(show) => self.set(c"secondary-sub-visibility", yes(show))?,
            Edit::Timing { delay, rate }
                if (0.9..=1.1).contains(&rate) && delay.unsigned_abs() <= 3600000 =>
            {
                self.require_loaded()?;
                self.set(c"sub-speed", &rate.to_string())?;
                self.control(Control::SubtitleDelay(f64::from(delay) / 1000.))?;
            }
            Edit::Codepage(cp)
                if matches!(&*cp, "auto" | "cp1256" | "cp1254" | "utf-8" | "utf-16") =>
            {
                self.set(c"sub-codepage", &cp)?
            }
            Edit::Style(x)
                if !x.font.trim().is_empty()
                    && x.font.len() <= 96
                    && !x.font.chars().any(char::is_control)
                    && x.margin <= 120
                    && x.shadow <= 10
                    && x.spacing.unsigned_abs() <= 20
                    && matches!(&*x.align, "left" | "center" | "right")
                    && (0.5..=2.).contains(&x.primary_scale)
                    && (0.5..=2.).contains(&x.secondary_scale)
                    && x.secondary_pos <= 45 =>
            {
                self.set(c"sub-font", &x.font)?;
                self.set(c"sub-bold", yes(x.bold))?;
                self.set(c"sub-align-x", &x.align)?;
                self.set(c"sub-shadow-offset", &x.shadow.to_string())?;
                self.set(c"sub-margin-y", &x.margin.to_string())?;
                self.set(c"sub-line-spacing", &x.spacing.to_string())?;
                self.set(c"sub-scale", &x.primary_scale.to_string())?;
                self.set(c"secondary-sub-scale", &x.secondary_scale.to_string())?;
                self.set(c"secondary-sub-pos", &x.secondary_pos.to_string())?;
                self.set(c"sub-ass-override", if x.preserve { "no" } else { "force" })?;
                self.set(
                    c"secondary-sub-ass-override",
                    if x.preserve { "no" } else { "strip" },
                )?;
                self.set(
                    c"sub-border-style",
                    if x.box_alpha == 0 {
                        "outline-and-shadow"
                    } else {
                        "background-box"
                    },
                )?;
                let alpha = if x.box_alpha == 0 { 128 } else { x.box_alpha };
                self.set(c"sub-back-color", &format!("#{alpha:02X}000000"))?;
                self.caption_look = Some(x);
            }
            Edit::Output(device)
                if device == "auto" || devices.iter().any(|(name, _)| name == &device) =>
            {
                if let Err(e) = self.set(c"audio-device", &device) {
                    self.set(c"audio-device", "auto")?;
                    return Err(e);
                }
            }
            Edit::Layout(layout) if matches!(&*layout, "auto-safe" | "stereo" | "5.1" | "7.1") => {
                self.set(c"audio-channels", &layout)?
            }
            Edit::Process(mix) => {
                let graph = mix.graph()?;
                if graph != self.audio_mix.graph()? {
                    self.set(c"af", &graph)?;
                }
                self.audio_mix = mix;
            }
            _ => return Err(Error::InvalidValue),
        }
        Ok(Report {
            devices,
            device: self
                .string(c"audio-device")
                .unwrap_or_else(|| "auto".into()),
            layout: self
                .string(c"audio-channels")
                .unwrap_or_else(|| "auto-safe".into()),
            rate: self.integer(c"audio-out-params/samplerate"),
            channels: self.string(c"audio-out-params/channels"),
            look: self.caption_look.clone(),
            mix: self.audio_mix.clone(),
            secondary: self.integer(c"secondary-sid").filter(|v| *v > 0),
            secondary_delay: self.number(c"secondary-sub-delay").unwrap_or_default(),
            visible: self.flag(c"secondary-sub-visibility").unwrap_or(false),
            speed: self.number(c"sub-speed").unwrap_or(1.),
            codepage: self
                .string(c"sub-codepage")
                .unwrap_or_else(|| "auto".into()),
            font: self
                .string(c"sub-font")
                .unwrap_or_else(|| "sans-serif".into()),
            bold: self.flag(c"sub-bold").unwrap_or(false),
            primary_scale: self.number(c"sub-scale").unwrap_or(1.),
            secondary_scale: self.number(c"secondary-sub-scale").unwrap_or(1.),
            secondary_pos: self.number(c"secondary-sub-pos").unwrap_or_default(),
        })
    }

    /// Resolve only the already selected local input, never a path from the IPC payload.
    pub fn studio_source(&mut self, sub: bool) -> Result<super::dialogue::Source, Error> {
        self.require_loaded()?;
        let file = self.local_file().ok_or(Error::InvalidPath)?;
        let id = self
            .integer(if sub { c"sid" } else { c"aid" })
            .ok_or(Error::InvalidValue)?;
        for i in 0..self.integer(c"track-list/count").unwrap_or(0).min(512) {
            let key = |field: &str| CString::new(format!("track-list/{i}/{field}")).unwrap();
            if self.integer(&key("id")) != Some(id)
                || self.string(&key("type")).as_deref() != Some(if sub { "sub" } else { "audio" })
            {
                continue;
            }
            let external = self.flag(&key("external")).unwrap_or(false);
            let path = if external {
                let p = PathBuf::from(
                    self.string(&key("external-filename"))
                        .ok_or(Error::InvalidPath)?,
                );
                if !sub || !is_local_path(&p) {
                    return Err(Error::InvalidPath);
                }
                p
            } else {
                file.to_owned()
            };
            let index = if external {
                0
            } else {
                self.integer(&key("ff-index"))
                    .filter(|i| *i >= 0)
                    .ok_or(Error::InvalidValue)?
            };
            return Ok(super::dialogue::Source {
                path,
                index,
                external,
                codepage: self.string(c"sub-codepage").unwrap_or_default(),
            });
        }
        Err(Error::InvalidValue)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn original_has_no_filter_or_gain() {
        let mut m = Mix::default();
        assert_eq!(m.graph().unwrap(), "");
        m.normalize = true;
        assert!(m.graph().unwrap().contains("loudnorm=I=-23:TP=-1.5"));
        m.target = 0;
        assert!(m.graph().is_err());
    }
    #[test]
    #[ignore = "requires libmpv and a local test clip"]
    fn native_audio_studio() {
        let library = PathBuf::from(std::env::var_os("OPENPLAYER_MPV_DLL").unwrap());
        let clip = PathBuf::from(std::env::var_os("OPENPLAYER_TEST_MEDIA").unwrap());
        let mut p = Player::initialize(&library, &[(c"vo", "null"), (c"ao", "null")]).unwrap();
        p.open(&clip).unwrap();
        for _ in 0..100 {
            if p.snapshot().status == crate::Status::Ready {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(30));
        }
        p.studio_source(false).unwrap();
        let mut tracks = vec![];
        for language in ["سلام", "İyi"] {
            let path = std::env::temp_dir()
                .join(format!("OpenPlayer-{language} {}.srt", std::process::id()));
            std::fs::write(
                &path,
                format!("1\n00:00:00,010 --> 00:00:05,110\n{language}\n"),
            )
            .unwrap();
            p.control(Control::LoadSubtitle(path.clone())).unwrap();
            for _ in 0..100 {
                let state = p.snapshot();
                if let Some(id) = state.details.subtitle_id
                    && state
                        .details
                        .tracks
                        .iter()
                        .any(|t| t.kind == "sub" && t.id == id && t.external == Some(true))
                    && !tracks.contains(&id)
                {
                    tracks.push(id);
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            let sub = p.studio_source(true).unwrap();
            assert!(sub.external);
            std::fs::remove_file(&path).unwrap();
        }
        assert_eq!(tracks.len(), 2);
        let state = p.studio(Edit::Secondary(Some(tracks[0]))).unwrap();
        assert_eq!(state.secondary, Some(tracks[0]));
        p.control(Control::Subtitle(None)).unwrap();
        p.control(Control::Subtitle(None)).unwrap();
        p.control(Control::ToggleSubtitles).unwrap();
        assert_eq!(p.snapshot().details.subtitle_id, Some(tracks[1]));
        assert_eq!(p.studio(Edit::Read).unwrap().secondary, Some(tracks[0]));
        let state = p.studio(Edit::SecondaryDelay(-250)).unwrap();
        assert!((state.secondary_delay + 0.25).abs() < 0.001);
        let state = p
            .studio(Edit::Timing {
                delay: 210,
                rate: 1.001,
            })
            .unwrap();
        assert!((state.speed - 1.001).abs() < 0.0001);
        assert!((p.snapshot().details.subtitle_delay - 0.21).abs() < 0.0001);
        p.studio(Edit::Secondary(None)).unwrap();
        for rate in [0.5, 0.75, 1.25, 1.5, 1.75, 2.] {
            p.control(Control::Speed(rate)).unwrap();
            assert_eq!(p.flag(c"audio-pitch-correction"), Some(true));
            assert!((p.snapshot().details.speed - rate).abs() < 0.001);
        }
        p.studio(Edit::Layout("stereo".into())).unwrap();
        p.studio(Edit::Process(Mix {
            profile: Profile::Voice,
            ..Mix::default()
        }))
        .unwrap();
        assert!(p.string(c"af").unwrap().contains("equalizer"));
        p.studio(Edit::Process(Mix {
            normalize: true,
            ..Mix::default()
        }))
        .unwrap();
        assert!(p.string(c"af").unwrap().contains("loudnorm"));
        p.studio(Edit::Process(Mix::default())).unwrap();
        assert!(!p.string(c"af").unwrap().contains("lavfi"));
    }
}
