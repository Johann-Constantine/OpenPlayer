use serde::{Deserialize, Serialize};
use std::{
    fs::File,
    io::Read,
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicU8, Ordering},
    },
};
use tokio::task::JoinHandle;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Proof {
    pub digest: [u8; 32],
    pub duration: u64,
    pub fps: u32,
}

impl Proof {
    pub fn compare(&self, other: &Self) -> &'static str {
        if self.digest != other.digest {
            "Different file · select the same copy"
        } else if self.duration.abs_diff(other.duration) > 100 || self.fps.abs_diff(other.fps) > 10
        {
            "Incompatible duration or timing"
        } else {
            "Ready"
        }
    }
}
pub(crate) struct Scan {
    progress: Arc<AtomicU8>,
    pub task: JoinHandle<std::io::Result<(Proof, File)>>,
}
impl Drop for Scan {
    fn drop(&mut self) {
        self.progress.store(255, Ordering::Relaxed);
    }
}
impl Scan {
    pub fn percent(&self) -> u8 {
        self.progress.load(Ordering::Relaxed)
    }
    pub fn start(path: PathBuf, duration: f64, fps: f64, key: [u8; 32]) -> Self {
        let progress = Arc::new(AtomicU8::new(0));
        let cancel = progress.clone();
        let task = tokio::task::spawn_blocking(move || {
            let mut options = File::options();
            options.read(true);
            #[cfg(windows)]
            {
                use std::os::windows::fs::OpenOptionsExt;
                // Retain read-only sharing while this proof is valid.
                options.share_mode(1);
            }
            let mut f = options.open(path)?;
            let meta = f.metadata()?;
            let len = meta.len();
            if !meta.is_file() || len == 0 {
                return Err(std::io::ErrorKind::InvalidData.into());
            }
            let mut hasher = blake3::Hasher::new_keyed(&key);
            let mut bytes = vec![0; 1024 * 1024];
            let mut count = 0u64;
            loop {
                let n = f.read(&mut bytes)?;
                if n == 0 {
                    break;
                }
                hasher.update(&bytes[..n]);
                count += n as u64;
                let pct = (count.saturating_mul(100) / len).min(99) as u8;
                if cancel.fetch_max(pct, Ordering::Relaxed) == 255 {
                    return Err(std::io::ErrorKind::Interrupted.into());
                }
            }
            if count != len || meta.modified()? != f.metadata()?.modified()? {
                return Err(std::io::ErrorKind::InvalidData.into());
            }
            Ok((
                Proof {
                    digest: *hasher.finalize().as_bytes(),
                    duration: (duration * 1000.).round() as u64,
                    fps: (fps * 1000.).round() as u32,
                },
                f,
            ))
        });
        Self { progress, task }
    }
}
