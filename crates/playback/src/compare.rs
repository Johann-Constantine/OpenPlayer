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
        let scaling = target.filter.scaling();
        if target.filter != Filter::OFF
            && (target.filter.provider().hdr()
                || !scaling
                || !paused.details.seekable
                || self.filters.failure.is_some())
        {
            return Err("The divider requires seekable SDR scaling or shaders. Motion and HDR cannot use a paused PNG comparison.".into());
        }
        if !paused.paused
            || !paused.has_video
            || target.hdr_output
            || (!scaling && target.effects == Effects::ORIGINAL)
            || self.flag(c"seeking") == Some(true)
        {
            return Err("Pause an enhanced SDR video and wait for seeking to finish.".into());
        }
        let size = self.geometry().ok_or("Waiting for video output")?;
        if size[0] * size[1] > 8_847_360 {
            return Err("Reduce the window to 4K or smaller for comparison.".into());
        }
        let baseline = if reference == Comparison::Smart {
            if target.effects.smart.is_none() {
                return Err("Smart Enhance is currently bypassed.".into());
            }
            Effects {
                smart: None,
                ..target.effects
            }
        } else if reference == Comparison::Standard {
            target.effects
        } else {
            Effects::ORIGINAL
        };
        let control = if reference == Comparison::Standard {
            target
                .filter
                .standard()
                .ok_or("Choose NVIDIA or Intel scaling for the standard comparison.")?
        } else if reference == Comparison::Smart {
            target.filter
        } else {
            Filter::OFF
        };
        let before = self
            .configure(Presentation {
                filter: control,
                effects: baseline,
                ..target
            })
            .map_err(|e| e.to_string())
            .and_then(|_| {
                if scaling {
                    self.synchronized_png(control, paused.position)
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
        let after = if scaling {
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
