//! Sparse, generation-scoped samples from the existing video decoder.
//! No media path, file access, secondary client, frame export or persistent data.
use super::Player;
use serde::Serialize;
use std::time::{Duration, Instant};

#[derive(Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Analysis {
    profile: Option<String>,
    level: Option<String>,
    dolby_vision_level: Option<i64>,
    max_fall: Option<f64>,
    bitrate: Option<f64>,
    reported_rate: Option<f64>,
    rolling_rate: Option<f64>,
    rate_samples: usize,
    format: Option<String>,
    aspect: Option<f64>,
    par: Option<f64>,
    matrix: Option<String>,
    range: Option<String>,
    interlaced: Option<bool>,
    rotation: i64,
    max_cll: Option<f64>,
    peak: Option<f64>,
    estimated_fps: Option<f64>,
    pub source: [i64; 2],
    pub crop: [i64; 2],
    pub fit: [i64; 2],
    pub ratios: [f64; 2],
    pub samples: usize,
    pub stable: bool,
    cuts: u8,
    metrics: Option<Metrics>,
    analysis_us: u64,
    attempts: u8,
}
#[derive(Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
struct Metrics {
    flat: f64,
    edges: f64,
    texture: f64,
    sharp: f64,
    block: f64,
    steps: f64,
    halos: f64,
    dark: f64,
    black: f64,
    white: f64,
    variation: f64,
}
#[derive(Default)]
pub(crate) struct Sampler {
    data: Analysis,
    pending: Option<u64>,
    last: Option<(Instant, f64)>,
    sequence: u64,
    frames: Vec<Metrics>,
    previous: Vec<u8>,
    metadata_at: Option<Instant>,
    rates: std::collections::VecDeque<(f64, f64)>,
}

fn measure(w: usize, h: usize, stride: usize, bytes: &[u8]) -> Option<(Metrics, Vec<u8>)> {
    if w < 64
        || h < 64
        || w > 4096
        || h > 4096
        || w * h > 2_304_000
        || stride < w * 4
        || stride.checked_mul(h - 1)?.checked_add(w * 4)? > bytes.len()
    {
        return None;
    }
    let mut m = Metrics::default();
    let mut count = 0.;
    let mut tiles = Vec::with_capacity(144);
    let mut boundary = [0.; 8];
    let mut sum = 0.;
    let mut square = 0.;
    // Contiguous source patches retain eight-pixel periodicity lost in a thumbnail.
    for j in 0..9 {
        for i in 0..16 {
            let x0 = ((w - 24) * i / 15 + 4) & !3;
            let y0 = ((h - 24) * j / 8 + 4) & !3;
            let mut avg = 0.;
            for y in y0..y0 + 16 {
                let luma = |x: usize| {
                    let p = &bytes[y * stride + 4 * x..];
                    (19 * p[0] as i32 + 183 * p[1] as i32 + 54 * p[2] as i32) >> 8
                };
                let (mut a, mut b, mut c) = (luma(x0 - 2), luma(x0 - 1), luma(x0));
                for x in x0..x0 + 16 {
                    let d = luma(x + 1);
                    let g = c - b;
                    let mag = g.abs();
                    boundary[x % 8] += mag.min(32) as f64;
                    let curvature = (g - (d - c)).abs();
                    m.flat += f64::from(mag <= 1 && (d - c).abs() <= 1);
                    m.edges += f64::from(mag > 25);
                    m.texture += f64::from((3..=22).contains(&mag) && curvature >= 8);
                    m.sharp += curvature.min(100) as f64;
                    m.steps += f64::from((2..=6).contains(&mag) && a == b && c == d);
                    m.halos +=
                        f64::from(mag >= 36 && (b - a) * g < -5 * mag && (d - c) * g < -5 * mag);
                    m.dark += f64::from(c < 50);
                    m.black += f64::from(c <= 4);
                    m.white += f64::from(c >= 251);
                    avg += c as f64;
                    square += (c * c) as f64;
                    count += 1.;
                    (a, b, c) = (b, c, d);
                }
            }
            sum += avg;
            tiles.push((avg / 256.) as u8);
        }
    }
    if square / count - (sum / count).powi(2) < 36. || (m.black + m.white) / count > 0.86 {
        return None;
    }
    let baseline = boundary.iter().sum::<f64>() / 8.;
    m.block = (boundary[0] - baseline) / (baseline + count / 8.);
    for v in [
        &mut m.flat,
        &mut m.edges,
        &mut m.texture,
        &mut m.sharp,
        &mut m.steps,
        &mut m.halos,
        &mut m.dark,
        &mut m.black,
        &mut m.white,
    ] {
        *v /= count;
    }
    Some((m, tiles))
}
impl Sampler {
    pub(super) fn accept(&mut self, id: u64, frame: Option<(usize, usize, usize, &[u8])>) {
        if self.pending != Some(id) {
            return;
        }
        self.pending = None;
        let start = Instant::now();
        let result = frame.and_then(|(w, h, s, b)| measure(w, h, s, b));
        self.data.analysis_us += start.elapsed().as_micros() as u64;
        let Some((mut m, tiles)) = result else {
            return;
        };
        if !self.previous.is_empty() {
            m.variation = tiles
                .iter()
                .zip(&self.previous)
                .map(|(a, b)| a.abs_diff(*b) as f64)
                .sum::<f64>()
                / tiles.len() as f64;
            if m.variation > 58. {
                self.data.cuts += 1;
            }
        }
        self.previous = tiles;
        self.frames.push(m);
        self.data.samples = self.frames.len();
        if self.frames.len() >= 3 {
            let median = |get: fn(&Metrics) -> f64| {
                let mut values: Vec<_> = self.frames.iter().map(get).collect();
                values.sort_by(f64::total_cmp);
                values[values.len() / 2]
            };
            macro_rules! pool {($($key:ident),*)=>{Metrics{$($key:median(|v|v.$key)),*}}}
            self.data.metrics = Some(pool!(
                flat, edges, texture, sharp, block, steps, halos, dark, black, white, variation
            ));
        }
    }
}

pub(crate) fn ratios(mut source: [i64; 2], fit: [i64; 2], rotation: i64) -> [f64; 2] {
    if rotation.rem_euclid(180) == 90 {
        source.swap(0, 1);
    }
    std::array::from_fn(|k| fit[k] as f64 / source[k].max(1) as f64)
}

impl Player {
    pub(super) fn cancel_analysis(&mut self) {
        if let Some(id) = self.sampler.pending {
            // SAFETY: client.h permits asynchronous cancellation on this live handle.
            unsafe {
                (self.api.abort)(self.handle.as_ptr(), id);
            }
        }
        self.sampler = Sampler {
            sequence: self.sampler.sequence,
            ..Default::default()
        };
    }
    pub fn analysis(&mut self, enabled: bool) -> Option<Analysis> {
        if !enabled || !self.state.has_video {
            if self.sampler.metadata_at.is_some() {
                self.cancel_analysis();
            }
            return None;
        }
        if self
            .sampler
            .metadata_at
            .is_none_or(|t| t.elapsed() > Duration::from_secs(4))
        {
            let reported = self
                .number(c"current-tracks/video/demux-bitrate")
                .filter(|r| *r > 0.)
                .or_else(|| {
                    self.string(c"current-tracks/video/metadata/BPS")?
                        .parse::<u64>()
                        .ok()
                        .filter(|n| *n > 0)
                        .map(|n| n as f64)
                });
            let rolling = self.number(c"video-bitrate").filter(|r| *r > 0.);
            let rates = &mut self.sampler.rates;
            let pos = self.state.position;
            if let Some(rate) = rolling
                && !self.state.seek_pending
                && !self.state.details.seeking
                && !self.state.details.buffering
                && !self.state.paused
                && rates.iter().all(|(p, _)| (p - pos).abs() >= 2.)
            {
                if rates.len() == 15 {
                    rates.pop_front();
                }
                rates.push_back((pos, rate));
            }
            let mean = (!rates.is_empty())
                .then(|| rates.iter().map(|x| x.1).sum::<f64>() / rates.len() as f64);
            let rate_samples = rates.len();
            let data = Analysis {
                dolby_vision_level: self.integer(c"current-tracks/video/dolby-vision-level"),
                max_fall: self.number(c"video-params/max-fall"),
                profile: self.string(c"current-tracks/video/codec-profile"),
                level: self.string(c"current-tracks/video/codec-level"),
                bitrate: reported.or(mean).or(rolling),
                reported_rate: reported,
                rolling_rate: rolling,
                rate_samples,
                format: self.pixel_info().0,
                aspect: self.number(c"video-params/aspect"),
                par: self.number(c"video-params/par"),
                matrix: self.string(c"video-params/colormatrix"),
                range: self.string(c"video-params/colorlevels"),
                interlaced: self.flag(c"video-frame-info/interlaced"),
                rotation: self.integer(c"video-params/rotate").unwrap_or_default(),
                max_cll: self.number(c"video-params/max-cll"),
                peak: self.number(c"video-params/max-luma"),
                estimated_fps: self.number(c"estimated-vf-fps"),
                ..self.sampler.data.clone()
            };
            self.sampler.data = data;
            self.sampler.metadata_at = Some(Instant::now());
        }
        let source = self.decoded_size()?;
        let crop = self.visible_size(source);
        let [_, _, w, h] = self.geometry()?;
        let d = &mut self.sampler.data;
        d.source = source;
        d.crop = crop;
        d.fit = [w, h];
        d.ratios = ratios(crop, d.fit, d.rotation);
        let s = &self.state;
        // Spread observations out for long features. No seeks or off-timeline reads.
        let feature = s.duration.is_some_and(|seconds| seconds >= 300.);
        let gap = if feature {
            match d.samples {
                0 | 1 => 4,
                2 => 10,
                3 => 20,
                _ => 40,
            }
        } else {
            3
        };
        d.stable = d.metrics.is_some() && d.cuts < 2 && (!feature || d.samples >= 4);
        if d.attempts < 7
            && d.samples < 5
            && self.sampler.pending.is_none()
            && source[0].saturating_mul(source[1]) <= 2_304_000
            && s.status == super::Status::Ready
            && !s.paused
            && !s.details.seeking
            && !s.details.buffering
            && s.position >= 1.
            && !matches!(s.details.transfer.as_deref(), Some("pq" | "hlg"))
            && self.filters.active == super::Filter::OFF
            && self.managed.display_active.is_none()
            && self.sampler.last.is_none_or(|(t, p)| {
                t.elapsed() >= Duration::from_secs(gap) && (p - s.position).abs() > 1.
            })
        {
            self.sampler.last = Some((Instant::now(), s.position));
            d.attempts += 1;
            self.sampler.sequence = self.sampler.sequence.wrapping_add(1);
            let id = self.sampler.sequence;
            let args = [
                c"screenshot-raw".as_ptr(),
                c"video".as_ptr(),
                std::ptr::null(),
            ];
            // SAFETY: mpv copies these constant, null-terminated arguments before returning.
            if unsafe { (self.api.command_async)(self.handle.as_ptr(), id, args.as_ptr()) } >= 0 {
                self.sampler.pending = Some(id);
            }
        }
        Some(d.clone())
    }
    pub(crate) fn visible_size(&self, source: [i64; 2]) -> [i64; 2] {
        let crop = [
            self.integer(c"video-params/crop-w"),
            self.integer(c"video-params/crop-h"),
        ];
        std::array::from_fn(|i| {
            crop[i]
                .filter(|v| (1..=source[i]).contains(v))
                .unwrap_or(source[i])
        })
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejected_black_samples_and_old_replies_do_not_build_confidence() {
        let mut s = Sampler::default();
        let mut pixels = vec![0u8; 320 * 180 * 4];
        let frame =
            |p: &[u8], sampler: &mut Sampler, id| sampler.accept(id, Some((320, 180, 1280, p)));
        s.pending = Some(4);
        frame(&pixels, &mut s, 4);
        assert_eq!(s.data.samples, 0);
        for (i, b) in pixels.chunks_mut(4).enumerate() {
            b.fill(((i % 320) / 8 * 6) as u8);
        }
        for id in 5..=7 {
            s.pending = Some(id);
            frame(&pixels, &mut s, id - 1);
            assert!(s.data.metrics.is_none());
            frame(&pixels, &mut s, id);
        }
        assert!(s.data.metrics.unwrap().block > 1.);
        eprintln!("four analyses {} microseconds", s.data.analysis_us);
    }
    #[test]
    fn distinguish_flat_graphics_from_fine_texture() {
        let mut frame = vec![0; 640 * 360 * 4];
        for (i, p) in frame.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            p.fill(if (i % 640 / 32 + i / 640 / 32) % 2 == 0 {
                200
            } else {
                40
            });
        }
        let (edges, _) = measure(640, 360, 2560, &frame).unwrap();
        assert!(edges.flat > 0.64 && edges.edges > 0.012 && edges.texture < 0.085);
        let mut x = 42u32;
        for p in frame.as_chunks_mut::<4>().0 {
            x = x.wrapping_mul(1664525).wrapping_add(1013904223);
            let value = p[0] + (x >> 27) as u8;
            p.fill(value);
        }
        let (texture, _) = measure(640, 360, 2560, &frame).unwrap();
        assert!(texture.texture > 0.17 && texture.flat < 0.42);
    }
    #[test]
    fn rotated_crop_and_viewport_use_physical_axes() {
        assert_eq!(ratios([720, 480], [960, 1440], 90), [2., 2.]);
        assert_eq!(ratios([1280, 720], [1280, 720], 0), [1., 1.]);
    }
}
