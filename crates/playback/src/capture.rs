//! Export uses explicit demuxer stream indices. mpv IDs are per-track-type.
use super::{Error, Player, is_local_path};
use std::{
    ffi::CString,
    path::{Path, PathBuf},
};

impl Player {
    pub fn capture_still(&mut self, path: &Path, mode: &str) -> Result<(), Error> {
        self.require_loaded()?;
        if !matches!(mode, "video" | "subtitles" | "window")
            || !is_local_path(path)
            || path.exists()
        {
            return Err(Error::InvalidPath);
        }
        let format = match path.extension().and_then(|x| x.to_str()) {
            Some("jpg") => "jpg",
            Some("png") => "png",
            Some("webp") => "webp",
            _ => return Err(Error::InvalidPath),
        };
        let filename = path.to_str().ok_or(Error::InvalidPath)?;
        self.set(c"screenshot-format", format)?;
        let result = self.command(&["screenshot-to-file", filename, mode]);
        self.set(c"screenshot-format", "png")?;
        result
    }

    /// The only external input allowed is a subtitle file already loaded by the player.
    pub fn export_track(&self, kind: &str, id: i64) -> Result<(i64, Option<PathBuf>), Error> {
        if id <= 0 || !matches!(kind, "sub" | "audio") {
            return Err(Error::InvalidValue);
        }
        for i in 0..self
            .integer(c"track-list/count")
            .unwrap_or_default()
            .min(1024)
        {
            let key = |field: &str| CString::new(format!("track-list/{i}/{field}")).unwrap();
            if self.integer(&key("id")) != Some(id)
                || self.string(&key("type")).as_deref() != Some(kind)
            {
                continue;
            }
            if self.flag(&key("external")) == Some(true) {
                if kind != "sub" {
                    return Err(Error::InvalidPath);
                }
                let path = PathBuf::from(
                    self.string(&key("external-filename"))
                        .ok_or(Error::InvalidPath)?,
                );
                if !is_local_path(&path) {
                    return Err(Error::InvalidPath);
                }
                let path = path.canonicalize()?;
                if !is_local_path(&path)
                    || !matches!(
                        path.extension()
                            .and_then(|s| s.to_str())
                            .unwrap_or_default()
                            .to_ascii_lowercase()
                            .as_str(),
                        "srt" | "ass" | "ssa" | "vtt"
                    )
                    || path.metadata()?.len() > 16 * 1024 * 1024
                {
                    return Err(Error::InvalidPath);
                }
                return Ok((0, Some(path)));
            }
            return self
                .integer(&key("ff-index"))
                .filter(|i| *i >= 0)
                .map(|idx| (idx, None))
                .ok_or(Error::InvalidValue);
        }
        Err(Error::InvalidValue)
    }
}
