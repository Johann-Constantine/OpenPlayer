//! Bounded, cancellable local FFmpeg reads. No access to the player thread.
use super::is_local_path;
use serde::Serialize;
use std::{
    io::{Read, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{Duration, Instant},
};

#[derive(Debug, Clone, PartialEq)]
pub struct Source {
    pub(super) path: PathBuf,
    pub(super) index: i64,
    pub(super) external: bool,
    pub(super) codepage: String,
}

#[derive(Debug, Serialize, Clone)]
pub struct Cue {
    pub start: f64,
    pub end: f64,
    pub text: String,
}
#[derive(Debug, Serialize)]
pub struct Alignment {
    pub delay: i32,
    pub rate: f64,
    pub confidence: f64,
    pub reliable: bool,
}
#[derive(Debug, Serialize)]
pub struct Meter {
    pub integrated: f64,
    pub peak: f64,
    pub short_max: f64,
}
type Analysis<T> = Result<T, String>;
const STEP: f64 = 0.05;
const LIMIT: f64 = 14400.;
const MAX_TEXT: u64 = 4 * 1024 * 1024;

#[derive(PartialEq, Copy, Clone)]
enum Task {
    Transcript,
    Activity,
    Loudness,
    Ass,
}
const CANCEL: &str = "Analysis canceled. Refresh if the selected tracks changed.";
fn decode(
    binary: &Path,
    source: &Source,
    task: Task,
    canceled: &impl Fn() -> bool,
) -> Analysis<Vec<u8>> {
    if canceled() {
        return Err(CANCEL.into());
    }
    let input = source
        .path
        .canonicalize()
        .map_err(|_| "Source unavailable")?;
    if !is_local_path(&input) || !input.is_file() {
        return Err("Choose a local file".into());
    }
    // Keep comments, style definitions and override tags in standalone ASS files.
    if task == Task::Ass && source.external {
        if !input
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("ass"))
        {
            return Err("Use SRT export for unstyled text".into());
        }
        let mut bytes = vec![];
        std::fs::File::open(input)
            .and_then(|f| f.take(MAX_TEXT + 1).read_to_end(&mut bytes))
            .map_err(|_| "Cannot read styled file")?;
        if bytes.len() as u64 > MAX_TEXT || !bytes.windows(13).any(|s| s == b"[Script Info]") {
            return Err("Choose a UTF-8 ASS file under 4 MiB".into());
        }
        return Ok(bytes);
    }
    let mut cmd = Command::new(binary);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    cmd.args([
        "-nostdin",
        "-hide_banner",
        "-nostats",
        "-threads",
        "2",
        "-filter_threads",
        "1",
        "-protocol_whitelist",
        "file",
        "-format_whitelist",
        if source.external {
            "srt,ass,webvtt"
        } else {
            "matroska,webm,mov,mp4,m4a,3gp,3g2,mj2,mpegts,mpeg,avi,asf,flv,aac,mp3,ogg,flac,wav"
        },
    ]);
    if source.external && matches!(&*source.codepage, "cp1256" | "cp1254") {
        cmd.args(["-sub_charenc", &source.codepage]);
    }
    cmd.arg("-i")
        .arg(input)
        .args(["-map", &format!("0:{}", source.index)]);
    if matches!(task, Task::Activity | Task::Loudness) {
        cmd.args(["-t", "14400"]);
    }
    let cap = match task {
        Task::Transcript => {
            cmd.args(["-f", "srt", "pipe:1"]);
            MAX_TEXT
        }
        Task::Ass => {
            cmd.args(["-c:s", "copy", "-f", "ass", "pipe:1"]);
            MAX_TEXT
        }
        Task::Activity => {
            // 4 kHz, 8-bit signed speech-band signal, 200 samples per 50 ms bin.
            cmd.args([
                "-af",
                "highpass=f=180,lowpass=f=1750",
                "-ac",
                "1",
                "-ar",
                "4000",
                "-f",
                "s8",
                "pipe:1",
            ]);
            58_000_000
        }
        Task::Loudness => {
            cmd.args(["-af", "ebur128=peak=true", "-f", "null", "-"]);
            48 * 1024 * 1024
        }
    };
    let loud = task == Task::Loudness;
    cmd.stdin(Stdio::null())
        .stdout(if loud { Stdio::null() } else { Stdio::piped() })
        .stderr(if loud { Stdio::piped() } else { Stdio::null() });
    let mut child = cmd
        .spawn()
        .map_err(|_| "Cannot start the verified FFmpeg component")?;
    let pipe: Box<dyn Read + Send> = if loud {
        Box::new(child.stderr.take().unwrap())
    } else {
        Box::new(child.stdout.take().unwrap())
    };
    // Close a full pipe rather than block the child or grow without bound.
    let output = std::thread::spawn(move || {
        let mut bytes = vec![];
        pipe.take(cap + 1).read_to_end(&mut bytes).map(|_| bytes)
    });
    let start = Instant::now();
    let status = loop {
        if canceled() || start.elapsed() > Duration::from_secs(1200) {
            let _ = child.kill();
            let _ = child.wait();
            let _ = output.join();
            return Err(CANCEL.into());
        }
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) => std::thread::sleep(Duration::from_millis(80)),
            Err(_) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err("Could not monitor FFmpeg".into());
            }
        }
    };
    let bytes = output
        .join()
        .map_err(|_| "Analysis failed")?
        .map_err(|_| "Cannot read media")?;
    if bytes.len() as u64 > cap {
        return Err("This track exceeds the analysis limit".into());
    }
    if !status.success() || bytes.is_empty() {
        return Err(
            "Cannot decode this track. Choose a compatible local audio or text subtitle track."
                .into(),
        );
    }
    Ok(bytes)
}
pub fn meter(binary: &Path, audio: &Source, canceled: &impl Fn() -> bool) -> Analysis<Meter> {
    let bytes = decode(binary, audio, Task::Loudness, canceled)?;
    let log = String::from_utf8_lossy(&bytes);
    let parse = |s: &str, key: &str| -> Option<f64> {
        s.split_once(key)?
            .1
            .split_whitespace()
            .next()?
            .parse::<f64>()
            .ok()
            .filter(|x| x.is_finite())
    };
    let last = log.rsplit_once("Summary:").ok_or("No loudness summary")?.1;
    let short_max = log
        .lines()
        .filter_map(|s| parse(s, " S:"))
        .reduce(f64::max)
        .ok_or("No short-term reading")?;
    Ok(Meter {
        integrated: parse(last, "I:").ok_or("Cannot measure this track")?,
        peak: parse(last, "Peak:").ok_or("No true peak detected")?,
        short_max,
    })
}
fn timestamp(s: &str) -> Option<f64> {
    let mut parts = s.trim().split(':');
    let value = parts.next()?.parse::<f64>().ok()? * 3600.
        + parts.next()?.parse::<f64>().ok()? * 60.
        + parts.next()?.replace(',', ".").parse::<f64>().ok()?;
    (0.0..=LIMIT).contains(&value).then_some(value)
}
fn parse_srt(bytes: &[u8]) -> Analysis<Vec<Cue>> {
    let raw = std::str::from_utf8(bytes)
        .map_err(|_| "Choose a subtitle encoding and reopen the subtitle")?
        .replace("\r\n", "\n");
    let mut cues = vec![];
    for block in raw.split("\n\n") {
        let mut lines = block.trim().lines();
        let Some((a, b)) = lines.find_map(|s| s.split_once("-->")) else {
            continue;
        };
        let (Some(start), Some(end)) = (timestamp(a), timestamp(b)) else {
            continue;
        };
        let text = lines.collect::<Vec<_>>().join("\n");
        if start < end && !text.is_empty() {
            if cues.len() >= 20_000 || text.len() > 16384 {
                return Err("This transcript exceeds the display limit".into());
            }
            cues.push(Cue { start, end, text })
        }
    }
    if cues.is_empty() {
        return Err("No timed text found".into());
    }
    cues.sort_by(|a, b| a.start.total_cmp(&b.start));
    Ok(cues)
}

pub fn transcript(binary: &Path, sub: &Source, canceled: &impl Fn() -> bool) -> Analysis<Vec<Cue>> {
    parse_srt(&decode(binary, sub, Task::Transcript, canceled)?)
}

fn activity(samples: &[u8]) -> Vec<bool> {
    let frames: Vec<_> = samples
        .as_chunks::<200>()
        .0
        .iter()
        .map(|buf| {
            let mut energy = 0.;
            let mut crossings = 0;
            let mut sign = false;
            for &b in buf {
                let v = b as i8;
                crossings += i32::from((v > 0) != sign);
                sign = v > 0;
                energy += f64::from(v).powi(2);
            }
            ((energy / 200.).sqrt(), crossings)
        })
        .collect();
    let mut out = vec![];
    for window in frames.chunks(600) {
        let mut rms: Vec<_> = window.iter().map(|w| w.0).collect();
        rms.sort_by(f64::total_cmp);
        let threshold = (rms[rms.len() / 5] * 1.9)
            .max(rms[rms.len() * 9 / 10] * 0.18)
            .max(0.48);
        out.extend(
            window
                .iter()
                .map(|&(v, z)| v >= threshold && (4..=145).contains(&z)),
        )
    }
    out
}
/// Compare a sparse cue mask to a prefix sum of activity. Normalize by cue duration and
/// background duty cycle. Ambiguity and disagreement between halves reject auto-apply.
fn correlate(cues: &[Cue], voice: &[bool], canceled: &impl Fn() -> bool) -> Analysis<Alignment> {
    let windows: Vec<_> = cues
        .iter()
        .filter(|c| (0.25..=12.).contains(&(c.end - c.start)))
        .step_by(cues.len().div_ceil(800).max(1))
        .collect();
    if windows.len() < 6 || voice.len() < 200 {
        return Err("More dialogue is needed for alignment".into());
    }
    let mut prefix = vec![0i32];
    for active in voice {
        prefix.push(*prefix.last().unwrap() + i32::from(*active))
    }
    let base = f64::from(*prefix.last().unwrap()) / voice.len() as f64;
    if !(0.01..=0.9).contains(&base) {
        return Err("Cannot isolate enough speech from silence or continuous audio".into());
    }
    let score = |rate: f64, shift: f64, lines: &[&Cue]| {
        let idx = |v: f64| (((v * rate + shift) / STEP).round() as usize).min(voice.len());
        let mut hits = 0;
        let mut count = 0.;
        for line in lines {
            hits += prefix[idx(line.end)] - prefix[idx(line.start)];
            count += (line.end - line.start) * rate / STEP;
        }
        ((f64::from(hits) / count - base) / (1. - base)).clamp(-1., 1.)
    };
    let mut candidates = vec![];
    for rate in [
        1.,
        0.999,
        1.001,
        0.998,
        1.002,
        24. / 25.,
        25. / 24.,
        23.976 / 25.,
        25. / 23.976,
    ] {
        if canceled() {
            return Err(CANCEL.into());
        }
        for n in -400..=400 {
            let shift = f64::from(n) * STEP;
            candidates.push((score(rate, shift, &windows), rate, shift))
        }
    }
    candidates.sort_by(|a, b| b.0.total_cmp(&a.0));
    let (confidence, rate, shift) = candidates[0];
    let end = windows.last().unwrap().end;
    let ambiguous = candidates.iter().skip(1).any(|&(s, r, d)| {
        s > confidence - 0.045
            && ((shift - d).abs() > 0.7 || ((rate - r) * end + shift - d).abs() > 0.7)
    });
    let (head, tail) = windows.split_at(windows.len() / 2);
    let reliable = !ambiguous
        && confidence > 0.32
        && score(rate, shift, head) > 0.2
        && score(rate, shift, tail) > 0.2;
    Ok(Alignment {
        delay: (shift * 1000.).round() as i32,
        rate,
        confidence: confidence.max(0.),
        reliable,
    })
}
pub fn align(
    binary: &Path,
    sub: &Source,
    audio: &Source,
    canceled: &impl Fn() -> bool,
) -> Analysis<Alignment> {
    let cues = transcript(binary, sub, canceled)?;
    let voice = activity(&decode(binary, audio, Task::Activity, canceled)?);
    correlate(&cues, &voice, canceled)
}

fn retime(raw: &str, ass: bool, rate: f64, delay: i32) -> Analysis<String> {
    let stamp = |t: &str| -> Analysis<String> {
        let t = (timestamp(t).ok_or("Invalid subtitle timestamp")? * rate
            + f64::from(delay) / 1000.)
            .max(0.);
        let f = if ass { 100 } else { 1000 };
        let v = (t * f as f64).round() as u64;
        let s = v / f;
        Ok(if ass {
            format!("{}:{:02}:{:02}.{:02}", s / 3600, s / 60 % 60, s % 60, v % f)
        } else {
            format!(
                "{:02}:{:02}:{:02},{:03}",
                s / 3600,
                s / 60 % 60,
                s % 60,
                v % f
            )
        })
    };
    let mut result = String::new();
    let mut count = 0;
    for line in raw.lines() {
        if ass && line.starts_with("Dialogue:") {
            let f: Vec<_> = line.splitn(4, ',').collect();
            if f.len() != 4 {
                return Err("Invalid ASS event".into());
            }
            result.push_str(&format!(
                "{},{},{},{}",
                f[0],
                stamp(f[1])?,
                stamp(f[2])?,
                f[3]
            ));
            count += 1;
        } else if !ass
            && let Some((a, b)) = line.split_once(" --> ")
            && timestamp(a).is_some()
        {
            result.push_str(&format!("{} --> {}", stamp(a)?, stamp(b)?));
            count += 1;
        } else {
            result.push_str(line)
        }
        result.push_str("\r\n")
    }
    if count == 0 {
        return Err("No timed events to export".into());
    }
    Ok(result)
}
pub fn export(
    binary: &Path,
    sub: &Source,
    destination: &Path,
    rate: f64,
    delay: i32,
    canceled: &impl Fn() -> bool,
) -> Analysis<()> {
    if !is_local_path(destination)
        || !destination
            .file_name()
            .is_some_and(|s| !s.to_string_lossy().contains(':'))
        || !destination
            .parent()
            .and_then(|p| p.canonicalize().ok())
            .is_some_and(|p| is_local_path(&p))
        || !(0.9..=1.1).contains(&rate)
        || delay.unsigned_abs() > 3600000
    {
        return Err("Invalid settings or destination".into());
    }
    let ass = match destination
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
        .as_deref()
    {
        Some("ass") => true,
        Some("srt") => false,
        _ => return Err("Choose .srt for text or .ass for an existing styled ASS track".into()),
    };
    let data = decode(
        binary,
        sub,
        if ass { Task::Ass } else { Task::Transcript },
        canceled,
    )?;
    let result = retime(
        std::str::from_utf8(&data).map_err(|_| "Use a UTF-8 subtitle file")?,
        ass,
        rate,
        delay,
    )?;
    if canceled() {
        return Err(CANCEL.into());
    }
    let mut file = std::fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(destination)
        .map_err(|_| "Choose a new filename in a writable folder")?;
    if file
        .write_all(result.as_bytes())
        .and_then(|_| file.sync_all())
        .is_err()
    {
        drop(file);
        let _ = std::fs::remove_file(destination);
        return Err("Cannot write subtitle copy".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    const TEXT: &str = "1\r\n00:00:00,020 --> 00:00:03,050\r\nچطور؟ Hi\r\n\r\n2\r\n00:00:03,055 --> 00:00:03,900\r\nİyi\r\n";
    #[test]
    fn subtitles_retime_preserves_text_and_ass_events() {
        let cues = parse_srt(TEXT.as_bytes()).unwrap();
        assert_eq!(cues[1].text, "İyi");
        assert!((cues[0].start - 0.02).abs() < 0.001);
        let shifted = retime(TEXT, false, 1., -35).unwrap();
        assert!(shifted.contains("00:00:00,000 --> 00:00:03,015"));
        let ass = "[Script Info]\nTitle: Test\n[Events]\nDialogue: 0,0:00:03.50,0:00:04.50,Staff,,0,0,0,,{\\b1}First, second";
        assert_eq!(
            retime(ass, true, 1.02, 500).unwrap(),
            "[Script Info]\r\nTitle: Test\r\n[Events]\r\nDialogue: 0,0:00:04.07,0:00:05.09,Staff,,0,0,0,,{\\b1}First, second\r\n"
        );
    }
    fn fixture(rate: f64, delay: f64) -> (Vec<Cue>, Vec<bool>) {
        let mut cues = vec![];
        let mut voice = vec![false; 16000];
        for i in 0..120 {
            let t = (i * 6 + 12) as f64 + ((i * 37 + i * i) % 19) as f64 / 10.;
            let cue = Cue {
                start: t,
                end: t + 1. + (i % 8) as f64 * 0.2,
                text: String::new(),
            };
            let bin = |v: f64| ((v * rate + delay) / STEP).round() as usize;
            voice[bin(cue.start)..bin(cue.end)].fill(true);
            cues.push(cue)
        }
        (cues, voice)
    }
    #[test]
    fn activity_from_signed_pcm_recovers_shift() {
        let (cues, voice) = fixture(1., 2.);
        let pcm: Vec<u8> = voice
            .iter()
            .flat_map(|&speech| {
                (0..200).map(move |i| {
                    if speech {
                        if i % 10 < 5 { 60 } else { 196 }
                    } else {
                        0
                    }
                })
            })
            .collect();
        let estimate = correlate(&cues, &activity(&pcm), &|| false).unwrap();
        assert!(estimate.reliable);
        assert_eq!(estimate.delay, 2000);
    }
    #[test]
    fn known_offsets_drift_and_cancellation() {
        for (rate, delay) in [(1., -2.), (1., 2.), (25. / 24., -0.85), (0.999, 1.25)] {
            let (cues, voice) = fixture(rate, delay);
            let estimate = correlate(&cues, &voice, &|| false).unwrap();
            assert!(estimate.reliable, "{estimate:?}");
            assert!((estimate.delay as f64 - delay * 1000.).abs() <= 150.);
            assert!((estimate.rate - rate).abs() < 0.0001);
            assert!(correlate(&cues, &voice, &|| true).is_err());
        }
    }
    #[test]
    fn reject_silence_continuous_audio_and_mismatched_edits() {
        let (cues, mut voice) = fixture(1., 0.);
        voice[8000..].fill(false);
        assert!(!correlate(&cues, &voice, &|| false).unwrap().reliable);
        for v in [false, true] {
            voice.fill(v);
            assert!(correlate(&cues, &voice, &|| false).is_err());
        }
        assert!(activity(&[0; 4000]).iter().all(|&v| !v));
    }
    #[test]
    #[ignore = "Requires real FFmpeg and local test fixture"]
    fn ffmpeg_transcript_export_meter() {
        let binary = PathBuf::from(std::env::var_os("OPENPLAYER_TEST_FFMPEG").unwrap());
        let clip = PathBuf::from(std::env::var_os("OPENPLAYER_TEST_MEDIA").unwrap());
        let path = std::env::temp_dir().join(format!("Türkçe {}.srt", std::process::id()));
        let output = path.with_extension("corrected.srt");
        std::fs::write(&path, TEXT).unwrap();
        let source = Source {
            path: path.clone(),
            index: 0,
            external: true,
            codepage: "auto".into(),
        };
        let cues = transcript(&binary, &source, &|| false).unwrap();
        assert_eq!(cues[1].text, "İyi");
        export(&binary, &source, &output, 1., 700, &|| false).unwrap();
        assert!(export(&binary, &source, &output, 1., 200, &|| false).is_err());
        assert!(
            std::fs::read_to_string(&output)
                .unwrap()
                .contains("00:00:00,720")
        );
        assert_eq!(std::fs::read_to_string(&path).unwrap(), TEXT);
        std::fs::remove_file(&output).unwrap();
        std::fs::remove_file(&path).unwrap();
        let audio = Source {
            path: clip,
            index: 1,
            external: false,
            codepage: "auto".into(),
        };
        let level = meter(&binary, &audio, &|| false).unwrap();
        eprintln!("{level:?}");
        assert!(level.integrated < 0.);
        assert!(
            !decode(&binary, &audio, Task::Activity, &|| false)
                .unwrap()
                .is_empty()
        );
    }
}
