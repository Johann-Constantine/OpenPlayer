use crate::Display;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Rect(pub i32, pub i32, pub i32, pub i32);

impl Rect {
    fn overlap(self, other: Self) -> u64 {
        u64::from(
            self.2
                .min(other.2)
                .saturating_sub(self.0.max(other.0))
                .max(0) as u32,
        ) * u64::from(
            self.3
                .min(other.3)
                .saturating_sub(self.1.max(other.1))
                .max(0) as u32,
        )
    }
}

/// A mirrored desktop has multiple targets at a single location. Never pick a
/// physical target for a preference just because its path was enumerated first.
pub fn protect_identities(displays: &mut [Display]) {
    let mut seen = std::collections::HashSet::new();
    let mut duplicates = std::collections::HashSet::new();
    for key in displays.iter().filter_map(|d| d.key.as_ref()) {
        if !seen.insert(key.clone()) {
            duplicates.insert(key.clone());
        }
    }
    for d in displays {
        if d.mirrored || d.key.as_ref().is_some_and(|k| duplicates.contains(k)) {
            d.key = None;
        }
    }
}

#[derive(Default)]
pub struct Target {
    current: Option<isize>,
    candidate: Option<(isize, Instant)>,
}

impl Target {
    pub fn select(
        &mut self,
        displays: &[Display],
        window: Option<Rect>,
        now: Instant,
    ) -> Option<usize> {
        let current = displays
            .iter()
            .position(|d| Some(d.monitor) == self.current);
        let area = |i: usize| window.map_or(0, |w| w.overlap(displays[i].bounds));
        let best = (0..displays.len()).max_by_key(|&i| area(i))?;
        let next = displays[best].monitor;
        if let Some(old) = current {
            // Retain the current output through small overlap changes and minimization.
            if area(best) as f64 <= area(old) as f64 * 1.15 {
                self.candidate = None;
                return current;
            }
            match self.candidate {
                Some((id, since)) if id == next => {
                    if now.duration_since(since) < Duration::from_millis(300) {
                        return current;
                    }
                }
                _ => {
                    self.candidate = Some((next, now));
                    return current;
                }
            }
        }
        // Startup and removal bypass the dwell interval.
        self.current = Some(next);
        self.candidate = None;
        Some(best)
    }
}

pub fn offscreen(displays: &[Display], rect: Rect) -> bool {
    !displays.is_empty() && displays.iter().all(|d| rect.overlap(d.bounds) == 0)
}
