//! FFmpeg plans shared by the Windows exporter and headless fixture tests.
//! User paths are never interpolated into filter graphs, output patterns or shell code.
#![cfg_attr(not(windows), allow(dead_code))]
use serde::Deserialize;
use std::{
    fs,
    io::{BufRead, BufReader},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::atomic::{AtomicBool, AtomicU64, Ordering},
    time::{Duration, Instant},
};

#[derive(Deserialize, Debug, PartialEq, Copy, Clone)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    Frame,
    Copy,
    Accurate,
    Quality,
    Small,
    Custom,
    Gif,
}

#[derive(Deserialize, Debug)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Recipe {
    pub generation: u64,
    pub mode: Mode,
    pub format: String,
    pub frame: String,
    pub start: f64,
    pub end: f64,
    pub audio: Option<i64>,
    pub subtitles: String,
    pub encoder: String,
    pub width: u32,
    pub fps: u32,
    pub kbps: u32,
    pub repeat: bool,
    pub dither: bool,
    pub crop: u32,
    pub clipboard: bool,
}

pub struct Source {
    pub file: PathBuf,
    pub audio: Option<i64>,
    pub subtitle: Option<(i64, Option<PathBuf>)>,
    pub delay: f64,
}

impl Recipe {
    pub fn duration(&self) -> f64 {
        self.end - self.start
    }
    pub fn validate(&self, duration: f64) -> Result<(), String> {
        let format = self.format.as_str();
        if self.mode == Mode::Frame {
            if matches!(format, "png" | "jpg" | "webp")
                && (matches!(self.frame.as_str(), "video" | "subtitles" | "window")
                    || (self.frame == "sdr" && format == "png"))
            {
                return Ok(());
            }
            return Err("Choose a frame format.".into());
        }
        if !duration.is_finite()
            || !self.start.is_finite()
            || !self.end.is_finite()
            || self.start < 0.
            || self.end > duration + 0.001
            || self.duration() < 0.04
        {
            return Err("Select at least 40 ms within this video.".into());
        }
        if !matches!(self.subtitles.as_str(), "none" | "burn" | "keep")
            || (self.subtitles == "keep" && (self.mode != Mode::Copy || format != "mkv"))
            || (self.subtitles == "burn" && self.mode == Mode::Copy)
        {
            return Err(
                "Burn subtitles with re-encoding or preserve a track with MKV Fast copy.".into(),
            );
        }
        if self.mode == Mode::Gif {
            if format != "gif"
                || self.duration() > 30.
                || !(96..=960).contains(&self.width)
                || !(1..=25).contains(&self.fps)
                || self.crop > 40
            {
                return Err("GIFs support up to 30 seconds, 960 px and 25 fps.".into());
            }
        } else if !matches!(format, "mp4" | "mkv" | "webm")
            || !(0..=120).contains(&self.fps)
            || (self.width != 0 && !(96..=7680).contains(&self.width))
            || (self.mode == Mode::Custom
                && (!(128..=100_000).contains(&self.kbps)
                    || !matches!(
                        self.encoder.as_str(),
                        "libx264"
                            | "libx265"
                            | "libsvtav1"
                            | "h264_nvenc"
                            | "h264_qsv"
                            | "h264_amf"
                    )))
        {
            return Err("Check the container, encoder, size, frame rate and bitrate.".into());
        }
        Ok(())
    }

    pub fn estimate(&self, file_bytes: u64, full: f64) -> u64 {
        let seconds = self.duration();
        match self.mode {
            Mode::Frame => 1_000_000,
            Mode::Copy => ((file_bytes as f64) * seconds / full) as u64,
            Mode::Gif => {
                (self.width as f64 * self.width as f64 * seconds * self.fps as f64 * 0.45) as u64
            }
            Mode::Custom => ((self.kbps + 192) as f64 * 125. * seconds) as u64,
            _ => 0,
        }
    }

    fn filters(&self, delay: f64) -> String {
        let mut filters = vec![];
        if self.subtitles == "burn" {
            // mpv's positive subtitle delay moves text later. Evaluate libass on the
            // original timeline then undo the timestamp transform before muxing.
            filters.push(format!(
                "setpts=PTS+({:.6})/TB,ass=track.ass,setpts=PTS-STARTPTS",
                self.start - delay
            ));
        }
        if self.mode == Mode::Gif {
            if self.crop > 0 {
                let scale = 100 - 2 * self.crop;
                filters.push(format!("crop=iw*{scale}/100:ih*{scale}/100"));
            }
            // Per-frame palettes keep memory bounded even on a tall, long GIF.
            let dither = if self.dither { "sierra2_4a" } else { "none" };
            filters.push(format!("fps={},scale=w='min({},iw)':h='min(960,ih)':force_original_aspect_ratio=decrease:flags=lanczos,split[a][b];[a]palettegen=stats_mode=single[p];[b][p]paletteuse=new=1:dither={dither}",self.fps,self.width));
        } else {
            if self.fps > 0 {
                filters.push(format!("fps={}", self.fps))
            }
            if self.width > 0 {
                filters.push(format!("scale=w='min({},iw)':h=-2", self.width));
            }
            filters.push("pad=ceil(iw/2)*2:ceil(ih/2)*2,format=yuv420p".into());
        }
        filters.join(",")
    }

    pub fn plan(&self, tool: &Path, source: &Source, stage: &Path) -> Result<Vec<Command>, String> {
        let mut commands = vec![];
        let mut command = base(tool, stage);
        if self.subtitles == "burn" {
            let (index, external) = source
                .subtitle
                .as_ref()
                .ok_or("Select a text subtitle first.")?;
            let mut extract = base(tool, stage);
            input(&mut extract, external.as_deref().unwrap_or(&source.file));
            extract.args([
                "-map",
                &format!("0:{index}"),
                "-map_metadata",
                "-1",
                "-c:s",
                "ass",
                "-fs",
                "16777216",
                "track.ass",
            ]);
            commands.push(extract);
        }
        command.args(["-ss", &format!("{:.6}", self.start)]);
        input(&mut command, &source.file);
        command.args(["-t", &format!("{:.6}", self.duration()), "-map", "0:V:0"]);
        if self.mode != Mode::Gif
            && let Some(index) = source.audio
        {
            command.args(["-map", &format!("0:{index}")]);
        }
        command.args(["-map_metadata", "-1", "-map_chapters", "-1"]);
        match self.mode {
            Mode::Copy => {
                if self.subtitles == "keep" {
                    match source.subtitle {
                        Some((index, None)) => {
                            command.args(["-map", &format!("0:{index}")]);
                        }
                        _ => return Err("Preserving a track requires an embedded subtitle.".into()),
                    }
                }
                command.args(["-c", "copy"]);
            }
            Mode::Gif => {
                command.args([
                    "-vf",
                    &self.filters(source.delay),
                    "-loop",
                    if self.repeat { "0" } else { "-1" },
                ]);
            }
            Mode::Frame => return Err("Use the frame capture path.".into()),
            _ => {
                let web = self.format == "webm";
                let encoder = if web {
                    "libvpx-vp9"
                } else if self.mode == Mode::Custom {
                    &self.encoder
                } else {
                    "libx264"
                };
                command.args([
                    "-vf",
                    &self.filters(source.delay),
                    "-c:v",
                    encoder,
                    "-threads",
                    "4",
                    "-c:a",
                    if web { "libopus" } else { "aac" },
                    "-b:a",
                    "192k",
                ]);
                if encoder == "libsvtav1" {
                    command.args(["-svtav1-params", "lp=4"]);
                }
                if encoder == "libx265" {
                    command.args(["-x265-params", "pools=4"]);
                }
                if self.mode == Mode::Custom {
                    command.args(["-b:v", &format!("{}k", self.kbps)]);
                } else {
                    let crf = match self.mode {
                        Mode::Quality => 16,
                        Mode::Small => 29,
                        _ => 21,
                    };
                    if web {
                        command.args(["-b:v", "0"]);
                    }
                    command.args(["-crf", &crf.to_string()]);
                }
            }
        }
        if self.format == "mp4" {
            command.args(["-movflags", "+faststart"]);
        }
        command.arg(format!("result.{}", self.format));
        commands.push(command);
        Ok(commands)
    }
}

fn base(tool: &Path, stage: &Path) -> Command {
    let mut c = Command::new(tool);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x08000000);
    }
    c.current_dir(stage)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .args([
            "-hide_banner",
            "-nostdin",
            "-n",
            "-v",
            "error",
            "-filter_threads",
            "2",
            "-progress",
            "pipe:1",
            "-nostats",
        ]);
    c
}

fn input(c: &mut Command, path: &Path) {
    // No nested playlists, network protocols, concat scripts, image sequences or devices.
    c.args(["-protocol_whitelist","file","-format_whitelist","matroska,webm,mov,mp4,m4a,3gp,3g2,mj2,avi,mpegts,mpeg,flv,asf,ogg,srt,ass,webvtt,gif,png_pipe,jpeg_pipe,webp_pipe","-threads","4","-i"]).arg(path);
}

pub fn hdr_png(tool: &Path, stage: &Path, file: &Path, stamp: f64, hlg: bool) -> Command {
    let mut c = base(tool, stage);
    c.args(["-ss", &format!("{stamp:.6}")]);
    input(&mut c, file);
    let transfer = if hlg { "arib-std-b67" } else { "smpte2084" };
    let graph = format!(
        "setparams=color_primaries=bt2020:color_trc={transfer}:colorspace=bt2020nc,zscale=t=linear:npl=100,format=gbrpf32le,zscale=p=bt709,tonemap=tonemap=mobius:desat=2,zscale=t=iec61966-2-1:m=gbr:r=full,format=rgb24"
    );
    c.args([
        "-map",
        "0:V:0",
        "-frames:v",
        "1",
        "-vf",
        &graph,
        "-update",
        "1",
        "result.png",
    ]);
    c
}

pub fn verify(tool: &Path, stage: &Path, r: &Recipe) -> Command {
    let format = &r.format;
    let mut c = base(tool, stage);
    c.arg("-xerror");
    input(&mut c, &PathBuf::from(format!("result.{format}")));
    c.args(["-map", "0:v:0"]);
    if r.audio.is_some() && r.mode != Mode::Gif {
        c.args(["-map", "0:a:0"]);
    }
    if r.subtitles == "keep" {
        c.args(["-map", "0:s:0", "-c:s", "copy"]);
    }
    c.args(["-f", "null", "-"]);
    c
}

pub fn run(
    command: &mut Command,
    cancel: &AtomicBool,
    progress: &AtomicU64,
) -> Result<f64, String> {
    if cancel.load(Ordering::Acquire) {
        return Err("Export cancelled.".into());
    }
    progress.store(0, Ordering::Relaxed);
    let mut child = command
        .spawn()
        .map_err(|_| "Could not start FFmpeg. Repair the installation.")?;
    let pipe = child.stdout.take().ok_or("No encoder progress stream.")?;
    let start = Instant::now();
    std::thread::scope(|scope| -> Result<(), String> {
        scope.spawn(move || {
            for line in BufReader::new(pipe).lines().map_while(Result::ok) {
                if let Some(value) = line
                    .strip_prefix("out_time_us=")
                    .and_then(|s| s.parse::<u64>().ok())
                {
                    progress.store(value, Ordering::Relaxed);
                }
            }
        });
        loop {
            match child.try_wait() {
                Ok(Some(status)) => {
                    if !status.success() {
                        return Err("FFmpeg failed. Try Accurate MP4 with no subtitles or check disk space.".into());
                    }
                    return Ok(());
                }
                Ok(None)
                    if !cancel.load(Ordering::Acquire)
                        && start.elapsed() < Duration::from_secs(4 * 3600) =>
                {
                    std::thread::sleep(Duration::from_millis(65));
                }
                _ => {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err("Export stopped. The destination was not replaced.".into());
                }
            }
        }
    })?;
    Ok(progress.load(Ordering::Relaxed) as f64 / 1e6)
}

/// Only remove the exact files written by this export. Never follow unexpected entries.
pub struct Stage(pub PathBuf);
impl Drop for Stage {
    fn drop(&mut self) {
        for name in [
            "track.ass",
            "energy.txt",
            "result.png",
            "result.jpg",
            "result.webp",
            "result.mp4",
            "result.mkv",
            "result.webm",
            "result.gif",
        ] {
            let _ = fs::remove_file(self.0.join(name));
        }
        let _ = fs::remove_dir(&self.0);
    }
}

#[derive(serde::Serialize, Debug)]
pub struct Opening {
    pub start: f64,
    pub end: f64,
}

/// Five energy values per second from only the first six minutes. No PCM file.
pub fn envelope(
    tool: &Path,
    stage: &Path,
    file: &Path,
    cancel: &AtomicBool,
    time: &AtomicU64,
) -> Result<Vec<f64>, String> {
    let mut c = base(tool, stage);
    input(&mut c, file);
    c.args(["-map","0:a:0","-t","360","-af","atrim=duration=360,aresample=8000,asetnsamples=n=1600,astats=metadata=1:reset=1:measure_perchannel=none:measure_overall=RMS_level,ametadata=print:key=lavfi.astats.Overall.RMS_level:file=energy.txt","-f","null","-"]);
    run(&mut c, cancel, time).map_err(|_| "Could not compare the audio tracks.")?;
    let energy = stage.join("energy.txt");
    let text = fs::read_to_string(&energy).map_err(|_| "No readable audio levels.")?;
    fs::remove_file(energy).map_err(|_| "Could not clear the analysis cache.")?;
    Ok(text
        .lines()
        .filter_map(|line| {
            line.strip_prefix("lavfi.astats.Overall.RMS_level=")?
                .parse::<f64>()
                .ok()
        })
        .take(1800)
        .map(|v| v.clamp(-60., 0.))
        .collect())
}

/// Rolling normalized correlation rejects static or quiet passages. A candidate
/// is *only* suggested for manual review, never treated as an automatic skip.
pub fn repeated(a: &[f64], b: &[f64], cancel: &AtomicBool) -> Option<Opening> {
    const WINDOW: usize = 60;
    let mut best = (0usize, 0usize);
    for offset in -(b.len() as i32)..a.len() as i32 {
        if cancel.load(Ordering::Relaxed) {
            return None;
        }
        let start = offset.max(0) as usize;
        let x = &a[start..];
        let y = &b[(-offset).max(0) as usize..];
        let mut sums = [0.; 5];
        let mut first = None;
        for i in 0..x.len().min(y.len()) {
            let mut add = |j: usize, k: f64| {
                let (u, v) = (x[j], y[j]);
                for (s, t) in sums.iter_mut().zip([u, v, u * u, v * v, u * v]) {
                    *s += t * k
                }
            };
            add(i, 1.);
            if i >= WINDOW {
                add(i - WINDOW, -1.)
            }
            if i + 1 < WINDOW {
                continue;
            }
            let n = WINDOW as f64;
            let [u, v, uu, vv, uv] = sums;
            let (p, q) = (uu - u * u / n, vv - v * v / n);
            if p > 3. * n
                && q > 3. * n
                && u > -44. * n
                && v > -44. * n
                && (uv - u * v / n) > 0.9 * (p * q).sqrt()
            {
                let from = *first.get_or_insert(i + 1 - WINDOW);
                let length = i + 1 - from;
                if length > best.1 {
                    best = (start + from, length)
                }
            } else {
                first = None
            }
        }
    }
    let (start, length) = best;
    (100..=1000).contains(&length).then_some(Opening {
        start: start as f64 / 5.,
        end: (start + length) as f64 / 5.,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sample(mode: Mode) -> Recipe {
        Recipe {
            generation: 1,
            mode,
            format: if mode == Mode::Gif { "gif" } else { "mp4" }.to_string(),
            frame: "video".into(),
            start: 1.,
            end: 11.,
            audio: Some(1),
            subtitles: "none".into(),
            encoder: "libx264".into(),
            width: 256,
            fps: 12,
            kbps: 1400,
            repeat: true,
            dither: true,
            crop: 0,
            clipboard: false,
        }
    }
    #[test]
    fn skip_matching() {
        let cancel = AtomicBool::new(false);
        let a: Vec<_> = (0..350)
            .map(|i| {
                if (45..230).contains(&i) {
                    -25. + ((i * i * i % 81) as f64) * 0.2
                } else {
                    -60.
                }
            })
            .collect();
        let b: Vec<_> = a[28..].iter().map(|x| x - 4.).collect();
        let found = repeated(&a, &b, &cancel).unwrap();
        assert!(found.start <= 10. && found.end >= 44.);
        assert!(repeated(&[-60.; 300], &[-60.; 300], &cancel).is_none());
        assert!(repeated(&a, &[-24.; 300], &cancel).is_none());
        cancel.store(true, Ordering::Relaxed);
        assert!(repeated(&a, &b, &cancel).is_none());
    }
    #[test]
    fn bounded_inputs() {
        let mut r = sample(Mode::Accurate);
        assert!(r.validate(11.).is_ok());
        assert!(r.validate(10.).is_err());
        r.start = f64::NAN;
        assert!(r.validate(11.).is_err());
        let mut r = sample(Mode::Gif);
        r.end = 60.;
        assert!(r.validate(61.).is_err());
        let mut r = sample(Mode::Custom);
        r.encoder = "libx264 -i /some/path".into();
        assert!(r.validate(11.).is_err());
        r.mode = Mode::Copy;
        r.format = "../other".into();
        assert!(r.validate(11.).is_err());
    }

    #[test]
    #[ignore = "requires FFmpeg with libass, libx264, libvpx and Opus"]
    fn real_export() {
        let tool = Path::new("ffmpeg");
        let temp = std::env::temp_dir().join(format!("Çağrı & frame '{}'", std::process::id()));
        fs::create_dir(&temp).unwrap();
        let clip = temp.join("Çağrı & خانواده % 2.mp4");
        let sub = temp.join("متن.srt");
        fs::write(&sub, "1\n00:00:00,250 --> 00:00:12,000\nTürkçe و فارسی\n").unwrap();
        assert!(
            Command::new(tool)
                .args([
                    "-loglevel",
                    "error",
                    "-f",
                    "lavfi",
                    "-i",
                    "testsrc2=size=320x180:rate=24",
                    "-f",
                    "lavfi",
                    "-i",
                    "sine=frequency=1000:sample_rate=32000",
                    "-t",
                    "12",
                    "-c:v",
                    "libx264",
                    "-g",
                    "48",
                    "-c:a",
                    "aac"
                ])
                .arg(&clip)
                .status()
                .unwrap()
                .success()
        );
        let cancel = AtomicBool::new(false);
        let progress = AtomicU64::new(0);
        assert_eq!(
            envelope(tool, &temp, &clip, &cancel, &progress)
                .unwrap()
                .len(),
            60
        );
        let source = Source {
            file: clip.clone(),
            audio: Some(1),
            subtitle: Some((0, Some(sub.clone()))),
            delay: 0.1,
        };
        for (mode, format) in [
            (Mode::Accurate, "mp4"),
            (Mode::Copy, "mkv"),
            (Mode::Gif, "gif"),
            (Mode::Small, "webm"),
        ] {
            let mut r = sample(mode);
            r.format = format.into();
            if mode != Mode::Copy {
                r.subtitles = "burn".into()
            }
            r.validate(12.).unwrap();
            let stage = Stage(temp.join("stage"));
            fs::create_dir(&stage.0).unwrap();
            for mut step in r.plan(tool, &source, &stage.0).unwrap() {
                run(&mut step, &cancel, &progress).unwrap();
            }
            let seconds = run(&mut verify(tool, &stage.0, &r), &cancel, &progress).unwrap();
            eprintln!("{mode:?}: {seconds}");
            let probe = Command::new("ffprobe")
                .args([
                    "-v",
                    "error",
                    "-show_entries",
                    "stream=codec_type,start_time,duration",
                    "-of",
                    "csv=p=0",
                ])
                .arg(stage.0.join(format!("result.{format}")))
                .output()
                .unwrap();
            assert!(probe.status.success());
            let details = String::from_utf8(probe.stdout).unwrap();
            eprintln!("{details}");
            let tracks = details
                .lines()
                .map(|l| l.split(',').collect::<Vec<_>>())
                .collect::<Vec<_>>();
            assert_eq!(tracks[0][0], "video");
            if mode == Mode::Gif {
                assert_eq!(tracks.len(), 1);
            } else {
                assert_eq!(tracks.len(), 2);
                assert_eq!(tracks[1][0], "audio");
                if mode != Mode::Copy {
                    assert!(
                        (tracks[0][1].parse::<f64>().unwrap()
                            - tracks[1][1].parse::<f64>().unwrap())
                        .abs()
                            < 0.1
                    );
                }
                if mode == Mode::Accurate {
                    assert!(
                        (tracks[0][2].parse::<f64>().unwrap()
                            - tracks[1][2].parse::<f64>().unwrap())
                        .abs()
                            < 0.1
                    );
                }
            }
            if mode != Mode::Copy {
                assert!((seconds - 10.).abs() < 0.15)
            } else {
                assert!(seconds > 9.)
            }
        }
        assert!(!temp.join("stage").exists());
        for hlg in [false, true] {
            let stage = Stage(temp.join("stage"));
            fs::create_dir(&stage.0).unwrap();
            run(
                &mut hdr_png(tool, &stage.0, &clip, 1., hlg),
                &cancel,
                &progress,
            )
            .unwrap();
            assert!(
                fs::read(stage.0.join("result.png"))
                    .unwrap()
                    .starts_with(b"\x89PNG")
            );
        }
        let now = Instant::now();
        std::thread::scope(|scope| {
            scope.spawn(|| {
                std::thread::sleep(Duration::from_millis(250));
                cancel.store(true, Ordering::Release);
            });
            let mut c = base(tool, &temp);
            c.args(["-re", "-f", "lavfi", "-i", "sine=d=10", "-f", "null", "-"]);
            assert!(
                run(&mut c, &cancel, &progress)
                    .unwrap_err()
                    .contains("stopped")
            );
        });
        assert!(now.elapsed() < Duration::from_secs(5));
        assert!(
            run(
                &mut verify(tool, &temp, &sample(Mode::Accurate)),
                &cancel,
                &progress
            )
            .is_err()
        );
        fs::remove_file(clip).unwrap();
        fs::remove_file(sub).unwrap();
        fs::remove_dir(temp).unwrap();
    }
}
