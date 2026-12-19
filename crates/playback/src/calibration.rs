//! Short headless calibration. No external media, scripts, audio or GPU load.
use crate::{Player, Status};
use serde::Serialize;
use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Measurement {
    pub elapsed_ms: f64,
    pub first_ms: Option<f64>,
    pub delivered_seconds: f64,
    pub filter_fps: f64,
    pub drops: Option<i64>,
    pub working: [i64; 2],
    pub recommended_height: u16,
}

fn frame(out: &mut [u8], t: usize) {
    // Frame 12 cuts to the opposite gradient. Pan a textured patch and a
    // bright 80px square (known x=40+16t) over synthetic subtitle strokes.
    for (y, row) in out.as_chunks_mut::<1280>().0.iter_mut().enumerate() {
        for (x, p) in row.iter_mut().enumerate() {
            let u = (x + 6 * t) % 1280;
            let l = (u / 8 + 32) as u8;
            *p = if (40 + 16 * t..120 + 16 * t).contains(&x) && (185..265).contains(&y) {
                235
            } else if (285..380).contains(&y) && (450..750).contains(&u) {
                if (u + y) % 6 < 3 { 60 } else { 164 }
            } else if (600..634).contains(&y) && (384..896).contains(&x) && x % 20 < 14 {
                if y % 10 < 7 { 225 } else { 16 }
            } else if t >= 12 {
                235 - l
            } else {
                l
            };
        }
    }
}
struct Fixture(PathBuf);
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}
fn fixture(probe: bool) -> io::Result<Fixture> {
    let path = std::env::temp_dir().join(format!(
        "openplayer-{}-{}.y4m",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos()
    ));
    let file = fs::File::create_new(&path)?;
    let guard = Fixture(path);
    let mut w = io::BufWriter::new(file);
    if probe {
        w.write_all(b"YUV4MPEG2 W320 H180 F24:1 Ip A1:1 C420jpeg\n")?;
        let mut pixels = vec![128; 320 * 180 * 3 / 2];
        for t in 0..72 {
            pixels[..320 * 180].fill(36);
            for row in pixels[..320 * 180]
                .as_chunks_mut::<320>()
                .0
                .iter_mut()
                .skip(40)
                .take(64)
            {
                row[t * 3..t * 3 + 48].fill(200);
            }
            w.write_all(b"FRAME\n")?;
            w.write_all(&pixels)?;
        }
        w.flush()?;
        return Ok(guard);
    }
    w.write_all(b"YUV4MPEG2 W1280 H720 F24:1 Ip A1:1 C420jpeg\n")?;
    let mut buf = vec![128; 1280 * 720 * 3 / 2];
    for t in 0..48 {
        frame(&mut buf[..1280 * 720], t % 24);
        w.write_all(b"FRAME\n")?;
        w.write_all(&buf)?;
    }
    w.flush()?;
    Ok(guard)
}

impl Player {
    /// Decode real media without creating a window or opening an audio device.
    pub fn headless(path: &Path) -> Result<Self, super::Error> {
        Self::initialize(path, &[(c"vo", "null"), (c"ao", "null")])
    }
    /// A fresh client allows testing a candidate DLL before changing the active selection.
    pub fn probe_runtime(path: &Path) -> Result<bool, String> {
        let mut p = Self::headless(path).map_err(|e| e.to_string())?;
        if !p.supports_mci() {
            return Err("FFmpeg Motion unavailable".into());
        }
        p.probe_display_controls().map_err(|e| e.to_string())
    }

    /// Offline functional check of the complete decoder → VS4 → MVTools chain.
    pub fn probe_vs(path: &Path) -> Result<(), String> {
        let file = fixture(true).map_err(|e| e.to_string())?;
        let mut p = Self::initialize(
            path,
            &[
                (c"vo", "null"),
                (c"ao", "null"),
                (c"hwdec", "no"),
                (c"framedrop", "no"),
            ],
        )
        .map_err(|e| e.to_string())?;
        p.open(&file.0).map_err(|e| e.to_string())?;
        let start = Instant::now();
        let mut installed = false;
        while start.elapsed() < Duration::from_secs(12) {
            let s = p.snapshot();
            if matches!(s.status, Status::Error | Status::Ended) {
                break;
            }
            if !installed && s.has_video && s.position > 0. {
                p.probe_mv_filter().map_err(|e| e.to_string())?;
                installed = true;
            }
            if installed
                && s.position >= 1.5
                && p.filtered_size() == Some([320, 180])
                && p.number(c"estimated-vf-fps")
                    .is_some_and(|n| (n - 48.).abs() < 0.5)
            {
                return Ok(());
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        Err("VS4 could not produce 48 fps timestamps at 320×180".into())
    }
    pub fn calibrate(path: &Path) -> Result<Measurement, String> {
        let file = fixture(false).map_err(|e| e.to_string())?;
        const GRAPH: &str = concat!(
            "lavfi=[scale=480:270:flags=fast_bilinear,",
            "minterpolate=fps=48:mi_mode=mci:scd=fdiff:scd_threshold=10:me=hexbs:mc_mode=obmc]"
        );
        let mut p = Self::initialize(
            path,
            &[
                (c"vo", "null"),
                (c"ao", "null"),
                (c"hwdec", "no"),
                (c"speed", "2"),
                (c"framedrop", "no"),
                (c"vf", GRAPH),
            ],
        )
        .map_err(|e| e.to_string())?;
        let start = Instant::now();
        p.open(&file.0).map_err(|e| e.to_string())?;
        let mut first = None;
        // The terminal interval of a finite MCI graph can be longer during
        // drain. Measure separate advancing timestamps in the steady section.
        let mut observed = Vec::new();
        let mut previous = 0.;
        loop {
            let s = p.snapshot();
            if (0.75..1.85).contains(&s.position)
                && s.position > previous
                && s.status == Status::Ready
                && let Some(fps) = p.number(c"estimated-vf-fps").filter(|n| n.is_finite())
            {
                previous = s.position;
                observed.push(fps);
            }
            if s.has_video && s.position > 0. {
                first.get_or_insert(start.elapsed().as_secs_f64() * 1000.);
            }
            if s.status == Status::Error || start.elapsed() > Duration::from_secs(6) {
                return Err("Calibration did not finish. Original playback is unchanged.".into());
            }
            if s.status == Status::Ended {
                let elapsed = start.elapsed().as_secs_f64();
                observed.sort_unstable_by(f64::total_cmp);
                let fps = observed
                    .get(observed.len() / 2)
                    .copied()
                    .unwrap_or_default();
                if observed.len() < 3
                    || p.filtered_size() != Some([480, 270])
                    || (fps - 48.).abs() > 0.5
                    || s.position < 1.8
                {
                    return Err(format!(
                        "Motion timing could not be verified ({fps:.1} fps, {:.2} s).",
                        s.position
                    ));
                }
                return Ok(Measurement {
                    elapsed_ms: elapsed * 1000.,
                    first_ms: first,
                    delivered_seconds: s.position,
                    filter_fps: fps,
                    drops: s.details.dropped,
                    working: [480, 270],
                    recommended_height: if elapsed > 1.65 {
                        180
                    } else if elapsed > 1.12 {
                        270
                    } else {
                        360
                    },
                });
            }
            std::thread::sleep(Duration::from_millis(3));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn synthetic_motion_has_known_positions_and_cut() {
        let mut buf = vec![0; 1280 * 720];
        frame(&mut buf, 0);
        assert_eq!(buf[1280 * 200 + 40], 235);
        frame(&mut buf, 12);
        assert_ne!(buf[1280 * 200 + 40], 235);
        assert_eq!(buf[1280 * 200 + 232], 235);
        assert!(buf[0] > 180);
    }
    #[test]
    #[ignore = "requires local libmpv with FFmpeg"]
    fn calibration_runtime() {
        let path = PathBuf::from(std::env::var_os("OPENPLAYER_MPV_DLL").unwrap());
        let gpu = Player::probe_runtime(&path).unwrap();
        eprintln!("Native Motion option roundtrip {gpu}");
        if std::env::var_os("OPENPLAYER_TEST_NEW_DLL").is_some() {
            assert!(gpu);
        }
        eprintln!("{:?}", Player::calibrate(&path).unwrap());
    }
}
