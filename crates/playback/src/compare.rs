use super::{Error, Filter, Player, Presentation, effects::Effects};
use std::{
    fs,
    time::{Duration, Instant},
};

#[derive(Clone, Copy, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Comparison {
    Original,
    Standard,
    Smart,
}

// Compare the installed chain, never the desired profile or an advertised capability.
// Preserve a temporal filter for both images so a generated frame stays identical.
impl Presentation {
    fn reference(self, reference: Comparison) -> Result<Self, &'static str> {
        if self.hdr_output {
            return Err("PNG comparison cannot preserve this HDR output. Hold Original instead.");
        }
        if self.filter.provider().hdr() {
            return Err("Waiting for processor output negotiation. Hold Original instead.");
        }
        let mut control = self;
        match reference {
            Comparison::Smart => {
                control
                    .effects
                    .smart
                    .take()
                    .ok_or("Smart Enhance is currently bypassed.")?;
            }
            Comparison::Standard => {
                control.filter = self
                    .filter
                    .standard()
                    .ok_or("Choose NVIDIA or Intel scaling for the standard comparison.")?;
            }
            Comparison::Original => {
                if self.filter.scaling() {
                    control.filter = Filter::OFF;
                } else if self.effects == Effects::ORIGINAL {
                    return Err("No picture adjustments to compare. Enable a filter first.");
                }
                control.effects = Effects::ORIGINAL;
            }
        }
        Ok(control)
    }
}

impl Player {
    fn window_png(&mut self) -> Result<Vec<u8>, Error> {
        let path = self.managed.directory()?.join("compare.png");
        if path.exists() {
            return Err(Error::InvalidPath);
        }
        let filename = path.to_str().ok_or(Error::InvalidPath)?;
        self.receive_events();
        self.managed.capture_failed = false;
        self.log_level(true)?;
        let result = self
            .command(&["screenshot-to-file", filename, "window"])
            .and_then(|_| Ok(fs::read(&path)?));
        let _ = fs::remove_file(path);
        self.receive_events();
        self.log_level(false)?;
        if self.managed.capture_failed {
            return Err(Error::Mpv {
                action: "compare".into(),
                message: "GPU readback unavailable. Use hold-to-view Original.".into(),
            });
        }
        result
    }

    pub fn compare(&mut self, target: Presentation) -> Result<(Vec<u8>, Vec<u8>), String> {
        self.compare_to(target, Comparison::Original)
    }

    fn synchronized_png(&mut self, filter: Filter, position: f64) -> Result<Vec<u8>, String> {
        let source = self.decoded_size().ok_or("Waiting for decoded video.")?;
        // VIDEO_RECONFIG is also sent for an accepted filter string. Wait
        // for an actual exact-seek restart at the same paused timestamp.
        self.receive_events();
        let serial = self.filters.restarted;
        self.seek(position).map_err(|e| e.to_string())?;
        let start = Instant::now();
        while start.elapsed() < Duration::from_millis(900) {
            self.receive_events();
            if self.filters.failure.is_some() || self.device_lost {
                break;
            }
            if self.filters.restarted != serial
                && self.flag(c"seeking") == Some(false)
                && self.flag(c"pause") == Some(true)
                && self.number(c"time-pos") == Some(position)
                && self.decoded_size() == Some(source)
                && self.filtered_size() == Some(filter.size(source))
            {
                return self.window_png().map_err(|e| e.to_string());
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        Err(
            "Could not synchronize the paused frame and filter size. Use playback bypass instead."
                .into(),
        )
    }

    pub fn compare_to(
        &mut self,
        target: Presentation,
        reference: Comparison,
    ) -> Result<(Vec<u8>, Vec<u8>), String> {
        let paused = self.snapshot();
        if !paused.paused || !paused.has_video || self.flag(c"seeking") == Some(true) {
            return Err("Pause the video and wait for seeking to finish.".into());
        }
        if self.filters.active != target.filter {
            return Err("Video processing changed. Wait for playback to settle and retry.".into());
        }
        if let Some(reason) = self.filters.failure {
            return Err(reason.into());
        }
        let baseline = target.reference(reference)?;
        let switching = baseline.filter != target.filter;
        if switching && !paused.details.seekable {
            return Err(
                "Changing the scaler requires a seekable file. Use playback bypass.".into(),
            );
        }
        let size = self.geometry().ok_or("Waiting for video output")?;
        if size[0] * size[1] > 8_847_360 {
            return Err("Reduce the window to 4K or smaller for comparison.".into());
        }
        let before = self
            .configure(baseline)
            .map_err(|e| e.to_string())
            .and_then(|_| {
                if switching {
                    self.synchronized_png(baseline.filter, paused.position)
                } else {
                    self.window_png().map_err(|e| e.to_string())
                }
            });
        // Restore on every path, including failed control readback.
        if let Err(e) = self.configure(target) {
            self.managed.failed = true;
            return Err(e.to_string());
        }
        let before = before?;
        let after = if switching {
            self.synchronized_png(target.filter, paused.position)?
        } else {
            self.window_png().map_err(|e| e.to_string())?
        };
        let now = self.snapshot();
        if self.managed.failed
            || self.filters.failure.is_some()
            || self.device_lost
            || !now.paused
            || now.generation != paused.generation
            || now.position != paused.position
            || self.geometry() != Some(size)
            || ![&before, &after].iter().all(|png| {
                png.starts_with(b"\x89PNG\r\n\x1a\n")
                    && png.get(16..24)
                        == Some(
                            [size[0] as u32, size[1] as u32]
                                .map(u32::to_be_bytes)
                                .as_flattened(),
                        )
            })
        {
            return Err("Renderer or frame changed. Pause and retry.".into());
        }
        Ok((before, after))
    }
    pub(super) fn geometry(&self) -> Option<[i64; 4]> {
        let w = self.integer(c"osd-width")?;
        let h = self.integer(c"osd-height")?;
        let video_w =
            w - self.integer(c"osd-dimensions/ml")? - self.integer(c"osd-dimensions/mr")?;
        let video_h =
            h - self.integer(c"osd-dimensions/mt")? - self.integer(c"osd-dimensions/mb")?;
        let dims = [w, h, video_w, video_h];
        dims.iter().all(|n| (1..=32768).contains(n)).then_some(dims)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn default_and_explicit_off_are_identical_and_never_signal_hdr_or_motion() {
        assert_eq!(Filter::default(), Filter::OFF);
        let mut desktop = Presentation {
            filter: Filter::default(),
            ..Presentation::SAFE
        };
        for _ in 0..2 {
            assert!(
                desktop
                    .reference(Comparison::Original)
                    .unwrap_err()
                    .starts_with("No picture")
            );
            desktop.effects.deband = 30;
            assert_eq!(
                desktop.reference(Comparison::Original).unwrap(),
                Presentation::SAFE
            );
            desktop.effects = Effects::ORIGINAL;
        }
        desktop.hdr_output = true;
        assert!(
            desktop
                .reference(Comparison::Original)
                .unwrap_err()
                .contains("HDR")
        );
    }
}
