//! Local queue imports. Network streams only enter through the explicit stream action.
use serde::Serialize;
use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

const MAX_FILES: usize = 10_000;
const MAX_DEPTH: usize = 32;
const EXTENSIONS: &[&str] = &[
    "mp4", "mkv", "webm", "mov", "avi", "mpg", "mpeg", "ts", "m2ts", "mts", "vob", "flv", "wmv",
    "3gp", "m4v", "ogv", "mxf", "mp3", "m4a", "flac", "aac", "wav", "ogg", "oga", "opus", "alac",
    "aiff", "wma", "ac3", "dts", "ape",
];

#[derive(Default, Serialize)]
pub struct Import {
    files: Vec<PathBuf>,
    skipped: usize,
    truncated: bool,
}

pub fn import(
    paths: Vec<PathBuf>,
    siblings: bool,
    id: u64,
    latest: &AtomicU64,
) -> Result<Import, String> {
    latest.fetch_max(id, Ordering::Relaxed);
    let mut result = Import::default();
    for path in paths {
        if !local(&path) {
            result.skipped += 1;
            continue;
        }
        if path.is_dir() {
            result.folder(&path, 0, true, id, latest)?;
        } else if extension(&path) == "m3u8" {
            result.playlist(&path, id, latest)?;
        } else if path.is_file() {
            if siblings
                && EXTENSIONS.contains(&extension(&path).as_str())
                && let Some(parent) = path.parent()
            {
                let mut adjacent = Import::default();
                adjacent.folder(parent, 0, false, id, latest)?;
                let original = path.canonicalize().ok();
                if let Some(index) = adjacent.files.iter().position(|p| {
                    p == &path
                        || original
                            .as_ref()
                            .is_some_and(|o| p.canonicalize().ok().as_ref() == Some(o))
                }) {
                    adjacent.files[index] = path;
                    return Ok(adjacent);
                }
            }
            result.files.push(path);
        } else {
            result.skipped += 1;
        }
        if result.full() {
            break;
        }
    }
    Ok(result)
}

fn local(path: &Path) -> bool {
    #[cfg(windows)]
    {
        use std::path::{Component, Prefix};
        path.is_absolute()
            && matches!(path.components().next(), Some(Component::Prefix(p)) if matches!(p.kind(), Prefix::Disk(_) | Prefix::VerbatimDisk(_)))
    }
    #[cfg(not(windows))]
    path.is_absolute()
}

fn extension(path: &Path) -> String {
    path.extension()
        .and_then(|ext| ext.to_str())
        .unwrap_or("")
        .to_ascii_lowercase()
}

impl Import {
    fn full(&mut self) -> bool {
        self.truncated |= self.files.len() >= MAX_FILES;
        self.truncated
    }

    fn folder(
        &mut self,
        path: &Path,
        depth: usize,
        recurse: bool,
        id: u64,
        latest: &AtomicU64,
    ) -> Result<(), String> {
        let Ok(entries) = fs::read_dir(path) else {
            self.skipped += 1;
            return Ok(());
        };
        let mut children = Vec::new();
        for entry in entries {
            if id != latest.load(Ordering::Relaxed) {
                return Err("Import canceled".into());
            }
            let Ok(entry) = entry else {
                self.skipped += 1;
                continue;
            };
            let Ok(kind) = entry.file_type() else {
                self.skipped += 1;
                continue;
            };
            if kind.is_symlink() {
                continue;
            }
            #[cfg(windows)]
            {
                use std::os::windows::fs::MetadataExt;
                // Junctions and other reparse points can lead outside the tree.
                if kind.is_dir()
                    && entry
                        .metadata()
                        .map_or(true, |m| m.file_attributes() & 0x400 != 0)
                {
                    continue;
                }
            }
            let child = entry.path();
            if kind.is_dir() && recurse && depth < MAX_DEPTH
                || kind.is_file() && EXTENSIONS.contains(&extension(&child).as_str())
            {
                children.push(child);
            }
            if children.len() > MAX_FILES {
                break;
            }
        }
        children.sort_by_cached_key(|path| natural_key(&path.to_string_lossy()));
        for child in children {
            if id != latest.load(Ordering::Relaxed) {
                return Err("Import canceled".into());
            }
            if child.is_dir() {
                self.folder(&child, depth + 1, true, id, latest)?;
            } else {
                self.files.push(child);
            }
            if self.full() {
                break;
            }
        }
        Ok(())
    }

    fn playlist(&mut self, path: &Path, id: u64, latest: &AtomicU64) -> Result<(), String> {
        if fs::metadata(path).map_err(|e| e.to_string())?.len() > 4 * 1024 * 1024 {
            return Err("Playlist exceeds 4 MiB".into());
        }
        let text = fs::read_to_string(path).map_err(|e| e.to_string())?;
        let parent = path.parent().ok_or("Missing playlist directory")?;
        for line in text.trim_start_matches('\u{feff}').lines().map(str::trim) {
            if id != latest.load(Ordering::Relaxed) {
                return Err("Import canceled".into());
            }
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let entry = parent.join(line);
            if line.contains("://")
                || !local(&entry)
                || !EXTENSIONS.contains(&extension(&entry).as_str())
                || !entry.is_file()
            {
                self.skipped += 1;
                continue;
            }
            self.files.push(entry);
            if self.full() {
                break;
            }
        }
        Ok(())
    }
}

fn natural_key(name: &str) -> String {
    let mut result = String::new();
    let lower = name.to_lowercase();
    let mut rest = lower.as_str();
    while !rest.is_empty() {
        let len = rest.bytes().take_while(u8::is_ascii_digit).count();
        if len > 0 {
            let number = rest[..len].trim_start_matches('0');
            result.push_str(&format!("{:04}{number}", number.len()));
            rest = &rest[len..];
        } else {
            let len = rest
                .find(|c: char| c.is_ascii_digit())
                .unwrap_or(rest.len());
            result.push_str(&rest[..len]);
            rest = &rest[len..];
        }
    }
    result
}

pub fn encode_playlist(target: &Path, paths: Vec<PathBuf>) -> Result<String, String> {
    let base = target.parent().ok_or("Missing playlist directory")?;
    let mut out = String::from("#EXTM3U\n");
    for path in paths {
        if !local(&path) || !EXTENSIONS.contains(&extension(&path).as_str()) {
            return Err("Only local media can be saved to an M3U8 playlist".into());
        }
        let name = path
            .strip_prefix(base)
            .unwrap_or(&path)
            .to_str()
            .ok_or("Invalid filename")?;
        if name.contains(['\n', '\r']) {
            return Err("Invalid filename".into());
        }
        if name.starts_with('#') {
            out.push_str("./");
        }
        out.push_str(name);
        out.push('\n');
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn orders_episodes_and_filters_remote_missing_and_nested_entries() {
        let root = std::env::temp_dir().join(format!("op-queue-{}", std::process::id()));
        fs::create_dir_all(&root).unwrap();
        let files = [root.join("Épisode 2.mp4"), root.join("Épisode 10.mp4")];
        for file in &files {
            fs::write(file, []).unwrap();
        }
        let latest = AtomicU64::new(0);
        let queue = import(vec![files[0].clone()], true, 1, &latest).unwrap();
        assert_eq!(queue.files, files);
        let list = root.join("queue.m3u8");
        let text = encode_playlist(&list, queue.files).unwrap();
        fs::write(
            &list,
            format!("{text}https://example.org/video.mp4\nqueue.m3u8\nmissing.mp4"),
        )
        .unwrap();
        let queue = import(vec![list], false, 2, &latest).unwrap();
        assert_eq!(queue.files, files);
        assert_eq!(queue.skipped, 3);
        assert!(import(vec![root.clone()], false, 1, &latest).is_err());
        fs::remove_dir_all(root).unwrap();
    }
}
