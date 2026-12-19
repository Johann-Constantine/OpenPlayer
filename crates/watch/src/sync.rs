use serde::{Deserialize, Serialize};

#[derive(Default, Clone, Serialize, Deserialize, PartialEq, Debug)]
#[serde(deny_unknown_fields)]
pub struct Caption {
    pub id: Option<i64>,
    pub language: String,
    // Room-keyed title, never raw metadata (which can contain paths).
    pub title: [u8; 32],
    pub delay: f64,
}

#[derive(Clone, Serialize, Deserialize, Debug)]
#[serde(deny_unknown_fields)]
pub struct Timeline {
    pub stamp: u64,
    pub position: f64,
    pub paused: bool,
    pub ended: bool,
    pub rate: f64,
    pub caption: Option<Caption>,
    pub revision: u64,
    pub seek: u64,
}
impl Default for Timeline {
    fn default() -> Self {
        Self {
            stamp: 0,
            position: 0.,
            paused: true,
            ended: false,
            rate: 1.,
            caption: None,
            revision: 0,
            seek: 0,
        }
    }
}
impl Timeline {
    pub fn valid(&self) -> bool {
        (0.25..=4.).contains(&self.rate)
            && (0.0..=31_536_000.).contains(&self.position)
            && self.caption.as_ref().is_none_or(|s| {
                s.language.len() <= 32
                    && s.language
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b == b'-')
                    && s.id.is_none_or(|v| v > 0)
                    && s.delay.abs() <= 3600.
            })
    }
    pub fn at(&self, host_ms: f64) -> f64 {
        self.position
            + if self.paused || self.ended {
                0.
            } else {
                (host_ms - self.stamp as f64).clamp(0., 5000.) * self.rate / 1000.
            }
    }
}

#[derive(Default)]
pub struct Clock {
    pub offset: f64,
    pub rtt: f64,
    pub jitter: f64,
    pub latency: f64,
    samples: usize,
}
impl Clock {
    // Four monotonic timestamps. Discount host processing and downweight queued packets.
    pub fn observe(&mut self, t0: u64, t1: u64, t2: u64, t3: u64) {
        let rtt = (t3.saturating_sub(t0)).saturating_sub(t2.saturating_sub(t1)) as f64;
        let offset = ((t1 as f64 - t0 as f64) + (t2 as f64 - t3 as f64)) / 2.;
        if self.samples == 0 || (offset - self.offset).abs() > 2000. {
            self.offset = offset;
            self.rtt = rtt;
            self.jitter = 0.;
        } else {
            self.jitter += ((rtt - self.rtt).abs() - self.jitter) / 8.;
            self.offset += (offset - self.offset) * if rtt <= self.rtt + 10. { 0.25 } else { 0.03 };
            self.rtt += (rtt - self.rtt) / 8.;
        }
        self.latency = (t3 as f64 + self.offset - t2 as f64).max(0.);
        self.samples += 1;
    }
}

#[derive(Default, Debug)]
pub struct Correction {
    pub seek: Option<f64>,
    pub paused: Option<bool>,
    pub rate: Option<f64>,
    pub caption: Option<Caption>,
}

#[derive(Default)]
pub struct Follower {
    pub drift: f64,
    pub activity: &'static str,
    last_seek: Option<u64>,
    last_jump: u64,
    trim: f64,
}
impl Follower {
    pub fn follow(
        &mut self,
        now: u64,
        target: &Timeline,
        local: &Timeline,
        busy: bool,
    ) -> Correction {
        let mut out = Correction::default();
        let delta = target.position - local.position;
        self.drift = delta * 1000.;
        let gap = self.drift.abs();
        let jump = self.last_seek != Some(target.seek);
        let paused = target.paused || target.ended;
        if !busy
            && (jump || now.saturating_sub(self.last_jump) > 1500)
            && (gap > 750. || ((jump || paused) && gap > 65.))
        {
            out.seek = Some(target.position);
            self.last_jump = now;
        }
        if !busy {
            self.last_seek = Some(target.seek);
        }
        if paused != local.paused {
            out.paused = Some(paused);
        }
        // Hysteresis prevents chatter at the boundary between correction bands.
        self.trim = if paused || busy || out.seek.is_some() || gap < 80. {
            0.
        } else if gap >= 250. || (self.trim.abs() > 0.02 && gap >= 200.) {
            0.05 * delta.signum()
        } else {
            0.015 * delta.signum()
        };
        let rate = (target.rate * (1. + self.trim)).clamp(0.25, 4.);
        if (rate - local.rate).abs() > 0.0001 {
            out.rate = Some(rate);
        }
        self.activity = if busy {
            "Buffering"
        } else if out.seek.is_some() {
            "Seeking"
        } else if self.trim != 0. {
            "Adjusting speed"
        } else {
            "In sync"
        };
        out
    }
}
