use super::{Error, Player, Presentation, effects::Effects};
use std::fs;

impl Player {
    fn window_png(&mut self) -> Result<Vec<u8>, Error> {
        let path = self.managed.directory()?.join("compare.png");
        if path.exists() {
            return Err(Error::InvalidPath);
        }
        self.managed.capture_failed = false;
        self.api.check(
            unsafe { (self.api.request_logs)(self.handle.as_ptr(), c"v".as_ptr()) },
            "enable screenshot diagnostics",
        )?;
        let result = self
            .command(&[
                "screenshot-to-file",
                path.to_str().ok_or(Error::InvalidPath)?,
                "window",
            ])
            .and_then(|_| Ok(fs::read(&path)?));
        let _ = fs::remove_file(path);
        unsafe { (self.api.request_logs)(self.handle.as_ptr(), c"warn".as_ptr()) };
        self.receive_events();
        if self.managed.capture_failed {
            return Err(Error::Mpv {
                action: "compare".into(),
                message: "GPU readback unavailable. Use hold-to-view Original.".into(),
            });
        }
        result
    }

    pub fn compare(&mut self, target: Presentation) -> Result<(Vec<u8>, Vec<u8>), String> {
        let paused = self.snapshot();
        if !paused.paused
            || !paused.has_video
            || target.hdr_output
            || target.effects == Effects::ORIGINAL
            || self.flag(c"seeking") == Some(true)
        {
            return Err("Pause an enhanced SDR video and wait for seeking to finish.".into());
        }
        let size = self.geometry().ok_or("Waiting for video output")?;
        if size[0] * size[1] > 8_847_360 {
            return Err("Reduce the window to 4K or smaller for comparison.".into());
        }
        let before = self
            .configure(Presentation {
                effects: Effects::ORIGINAL,
                ..target
            })
            .and_then(|_| self.window_png());
        // Always attempt restoration, even if the first screenshot failed.
        if let Err(e) = self.configure(target) {
            self.managed.failed = true;
            return Err(e.to_string());
        }
        let before = before.map_err(|e| e.to_string())?;
        let after = self.window_png().map_err(|e| e.to_string())?;
        let now = self.snapshot();
        if self.managed.failed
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
