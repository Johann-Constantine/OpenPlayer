//! Immutable, opt-in components. Only manifest URLs and fixed members may be used.
//! The renderer stays loaded until restart, including on repair and rollback.
mod host;
pub fn probe_host() -> bool {
    host::probe_host()
}
pub fn activate_host() {
    host::activate();
}
use openplayer_playback::Player;
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{self, Read},
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::Command,
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};

struct Package {
    id: &'static str,
    url: &'static str,
    archive: &'static str,
    file: &'static str,
    digest: &'static str,
    size: u64,
}
const GPU: Package = Package {
    id: "mpv-af46702",
    url: "https://github.com/zhongfly/mpv-winbuild/releases/download/2026-12-18-af46702b05/mpv-dev-x86_64-20261218-git-af46702b05.7z",
    archive: "2a3de8fc19ef4b49c8c0478075e44e5a581a4ee556422e96963a2daeaf3ac19b",
    file: "libmpv-2.dll",
    digest: "a01a941dc4b2a5dc1fc5863c9ab3dc14ea237f89019b084fdbf87e3f88545683",
    size: 33641848,
};
const FLOW: Package = Package {
    id: "flow-badc0de",
    url: "https://github.com/Z1xus/open-svpflow/releases/download/nightly-20261216-badc0de43f58/x86_64-pc-windows-msvc.zip",
    archive: "bfe72f4441e1e405b606902910272cc9f3eb52aea4438aba1b8771afc8e5fddd",
    file: "svpflow2_vs.dll",
    digest: "53d2bd92c3b85547e1ea8aea87d95dd59312b05ef7ae03ad87ba9ad39e90e088",
    size: 4096088,
};
static BUSY: AtomicBool = AtomicBool::new(false);
static CANCEL: AtomicBool = AtomicBool::new(false);

fn root() -> io::Result<PathBuf> {
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .map(|p| p.join("OpenPlayer").join("components"))
        .ok_or_else(|| io::Error::other("Local application data unavailable"))
}

pub(crate) fn verify(path: &Path, expected: &str) -> bool {
    let Ok(mut f) = fs::File::open(path) else {
        return false;
    };
    let mut h = Sha256::new();
    let mut buf = [0; 65536];
    loop {
        match f.read(&mut buf) {
            Ok(0) => {
                return h
                    .finalize()
                    .iter()
                    .map(|b| format!("{b:02x}"))
                    .collect::<String>()
                    == expected;
            }
            Ok(n) => h.update(&buf[..n]),
            Err(_) => return false,
        }
    }
}
impl Package {
    fn active(&self, root: &Path) -> Option<PathBuf> {
        let dir = root.join(self.id);
        let path = dir.join(self.file);
        (dir.join("enabled").is_file() && verify(&path, self.digest)).then_some(path)
    }
    fn disable(&self, root: &Path, remove: bool) -> io::Result<()> {
        let dir = root.join(self.id);
        let marker = dir.join("enabled");
        if marker.exists() {
            fs::remove_file(marker)?;
        }
        if remove && dir.exists() {
            let library = dir.join(self.file);
            if library.exists() && fs::remove_file(library).is_err() {
                fs::write(dir.join("remove"), b"")?;
            }
        }
        Ok(())
    }
}

pub fn startup() -> Option<PathBuf> {
    let base = root().ok()?;
    for pkg in [FLOW, GPU] {
        let flag = base.join(pkg.id).join("remove");
        if flag.is_file()
            && pkg.disable(&base, true).is_ok()
            && !base.join(pkg.id).join(pkg.file).exists()
        {
            let _ = fs::remove_file(flag);
        }
    }
    if std::env::var_os("OPENPLAYER_SAFE_MODE").is_some() {
        return None;
    }
    GPU.active(&base)
}

/// Run only from a child of the installer. Do not load arbitrary paths from argv.
pub fn probe() -> bool {
    let Ok(dir) = root() else {
        return false;
    };
    let Some(id) = std::env::args_os()
        .nth(2)
        .and_then(|v| v.to_str()?.parse::<u128>().ok())
    else {
        return false;
    };
    let p = dir.join(format!("staging-{id}")).join(GPU.file);
    verify(&p, GPU.digest) && Player::probe_runtime(&p) == Ok(true)
}

fn diagnostic(bytes: &[u8]) -> String {
    let text = String::from_utf8_lossy(bytes);
    let mut result = Vec::new();
    for line in text.lines().rev() {
        let line = line.trim();
        if line.is_empty()
            || line.contains(['\\', '/', '@', '?', '=', '%'])
            || line.chars().any(char::is_control)
        {
            continue;
        }
        if line.starts_with("OP ")
            || line.starts_with("curl: (")
            || line.contains("Error:")
            || line.starts_with("Fatal Python error:")
        {
            result.push(line.chars().take(180).collect::<String>());
            if result.len() >= 6 {
                break;
            }
        }
    }
    result.reverse();
    result.join("\n")
}

fn wait(cmd: &mut Command, seconds: u64) -> io::Result<()> {
    wait_with_cancel(cmd, seconds, &CANCEL)
}
fn wait_with_cancel(cmd: &mut Command, seconds: u64, cancelled: &AtomicBool) -> io::Result<()> {
    use std::process::Stdio;
    let stage = match Path::new(cmd.get_program())
        .file_name()
        .and_then(|s| s.to_str())
    {
        Some("curl.exe") => "HTTPS download",
        Some("tar.exe") => "Archive extraction",
        Some("python.exe") => "Python 3.12.10 · VapourSynth R82 · MVTools 29",
        _ if cmd.get_args().any(|s| s == "--openplayer-probe-vs") => "VS4 playback verification",
        _ => "Playback engine verification",
    };
    if cancelled.load(Ordering::Acquire) {
        return Err(io::Error::other(format!("{stage} cancelled.")));
    }
    let mut child = cmd
        .creation_flags(0x08000000)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| {
            io::Error::other(format!(
                "{stage} could not start. Check permissions, missing files and quarantine. {e}"
            ))
        })?;
    let mut stderr = child.stderr.take().unwrap();
    let reader = std::thread::spawn(move || {
        let mut buf = [0; 1024];
        let mut tail = Vec::new();
        while let Ok(n) = stderr.read(&mut buf) {
            if n == 0 {
                break;
            }
            tail.extend_from_slice(&buf[..n]);
            tail.drain(..tail.len().saturating_sub(4096));
        }
        diagnostic(&tail)
    });
    let begin = Instant::now();
    let (status, abort) = loop {
        let cancel = cancelled.load(Ordering::Acquire);
        if cancel || begin.elapsed() >= Duration::from_secs(seconds) {
            let _ = child.kill();
            break (
                child.wait()?,
                Some(if cancel { "cancelled" } else { "timed out" }),
            );
        }
        if let Some(status) = child.try_wait()? {
            break (status, None);
        }
        std::thread::sleep(Duration::from_millis(80));
    };
    let detail = reader.join().unwrap_or_default();
    if abort.is_none() && status.success() {
        return Ok(());
    }
    let code = status.code().unwrap_or(-1) as u32;
    let advice = match (abort, code) {
        (Some("cancelled"), _) => "No restart needed for this attempt.",
        (Some(_), _) => "Check network, file locks and security software before retrying.",
        (_, 0xc0000135) => "Missing dependent DLL. Verify the x64 runtime and repair.",
        (_, 0xc000007b) => "Invalid binary format. Check x64 architecture.",
        _ if detail.contains("runtime missing") => "Repair the Microsoft x64 runtime.",
        _ if stage == "HTTPS download" => "Check internet access, proxy and distribution server.",
        _ if stage == "Archive extraction" => "Check free space, permissions and Windows tar.",
        _ if stage == "VS4 playback verification" => {
            "Check the playback engine update and restart."
        }
        _ => "Check the last verification step and repair. Check quarantine if files are missing.",
    };
    Err(io::Error::other(format!(
        "{stage} {}. {advice}\nExit {code} (0x{code:08X}) · {:.1} s\n{detail}",
        abort.unwrap_or("failed"),
        begin.elapsed().as_secs_f32()
    )))
}
struct Stage(PathBuf);
impl Drop for Stage {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn system_dir() -> io::Result<PathBuf> {
    let mut system = [0u16; 512];
    let len = unsafe {
        windows::Win32::System::SystemInformation::GetSystemDirectoryW(Some(&mut system))
    } as usize;
    if len == 0 || len >= system.len() {
        return Err(io::Error::other("System tools unavailable"));
    }
    let sys = PathBuf::from(String::from_utf16_lossy(&system[..len]));
    Ok(sys)
}
fn download(sys: &Path, archive: &Path, url: &str, size: u64, hash: &str) -> io::Result<()> {
    wait(
        Command::new(sys.join("curl.exe"))
            .args([
                "-q",
                "--silent",
                "--show-error",
                "--fail",
                "--location",
                "--proto",
                "=https",
                "--max-filesize",
                &size.to_string(),
                "--output",
            ])
            .arg(archive)
            .arg(url),
        180,
    )?;
    if fs::metadata(archive)?.len() != size || !verify(archive, hash) {
        return Err(io::Error::other("Package failed integrity verification."));
    }
    Ok(())
}

fn install(pkg: &Package, base: &Path) -> io::Result<()> {
    let dir = base.join(pkg.id);
    fs::create_dir_all(&dir)?;
    let path = dir.join(pkg.file);
    let pending = dir.join("remove");
    if pending.exists() {
        fs::remove_file(pending)?;
    }
    let id = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(io::Error::other)?
        .as_nanos();
    let stage = base.join(format!("staging-{id}"));
    fs::create_dir(&stage)?;
    let guard = Stage(stage);
    let stage = &guard.0;
    let file = stage.join(pkg.file);
    let archive = stage.join("package");
    if verify(&path, pkg.digest) {
        fs::copy(&path, &file)?;
    } else {
        let sys = system_dir()?;
        download(&sys, &archive, pkg.url, pkg.size, pkg.archive)?;
        wait(
            Command::new(sys.join("tar.exe"))
                .arg("-xf")
                .arg(&archive)
                .arg("-C")
                .arg(stage)
                .arg(pkg.file),
            45,
        )?;
    }
    if !verify(&file, pkg.digest) {
        return Err(io::Error::other("Extracted library failed verification."));
    }
    if pkg.id == FLOW.id {
        host::install_host(base, Some(&file))?;
    }
    if pkg.id == GPU.id {
        wait(
            Command::new(std::env::current_exe()?)
                .arg("--openplayer-probe-motion")
                .arg(id.to_string()),
            30,
        )?;
    }
    if CANCEL.load(Ordering::Acquire) {
        return Err(io::Error::other("Installation cancelled."));
    }
    if !verify(&path, pkg.digest) {
        fs::rename(&file, &path)?;
    }
    fs::write(dir.join("enabled"), pkg.digest)?;
    Ok(())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Component {
    id: &'static str,
    url: &'static str,
    size: u64,
    status: &'static str,
}

#[tauri::command]
pub async fn components(action: String, component: String) -> Result<Vec<Component>, String> {
    if action == "cancel" {
        CANCEL.store(true, Ordering::Release);
        return Ok(vec![]);
    }
    tauri::async_runtime::spawn_blocking(move || -> io::Result<_> {
        let base = root()?;
        if action != "list" {
            if BUSY.swap(true, Ordering::AcqRel) {
                return Err(io::Error::other("Another installation is running."));
            }
            struct Busy;
            impl Drop for Busy {
                fn drop(&mut self) {
                    BUSY.store(false, Ordering::Release);
                }
            }
            let _busy = Busy;
            CANCEL.store(false, Ordering::Release);
            if component == host::ID {
                match action.as_str() {
                    "install" => host::install_host(&base, None)?,
                    "disable" | "remove" => host::disable(&base, action == "remove")?,
                    _ => return Err(io::Error::other("Unknown action")),
                }
            } else {
                let p = match component.as_str() {
                    "mpv-af46702" => &GPU,
                    "flow-badc0de" => &FLOW,
                    _ => return Err(io::Error::other("Unknown component")),
                };
                match action.as_str() {
                    "install" => install(p, &base)?,
                    "disable" | "remove" => p.disable(&base, action == "remove")?,
                    _ => return Err(io::Error::other("Unknown action")),
                }
            }
            crate::discovery::rescan();
        }
        Ok([GPU, FLOW]
            .into_iter()
            .map(|pkg| {
                let dir = base.join(pkg.id);
                let path = dir.join(pkg.file);
                let status = if dir.join("remove").exists() {
                    "Removal pending restart"
                } else if !path.exists() {
                    if dir.join("enabled").exists() {
                        "Missing"
                    } else {
                        "Available"
                    }
                } else if !verify(&path, pkg.digest) {
                    "Broken"
                } else if !dir.join("enabled").exists() {
                    "Disabled"
                } else if pkg.id == GPU.id {
                    "Verified"
                } else {
                    "Installed"
                };
                Component {
                    id: pkg.id,
                    url: pkg.url,
                    size: pkg.size,
                    status,
                }
            })
            .chain([host::component(&base)])
            .collect::<Vec<_>>())
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn process_cancellation_timeout_and_failed_start_are_distinct() {
        let mut cmd = Command::new("no-such-openplayer-python.exe");
        let flag = AtomicBool::new(true);
        assert!(
            wait_with_cancel(&mut cmd, 2, &flag)
                .unwrap_err()
                .to_string()
                .contains("cancelled")
        );
        flag.store(false, Ordering::Release);
        assert!(
            wait_with_cancel(&mut cmd, 2, &flag)
                .unwrap_err()
                .to_string()
                .contains("could not start")
        );
        let mut child = Command::new(std::env::current_exe().unwrap());
        child.arg("--list");
        assert!(
            wait_with_cancel(&mut child, 0, &flag)
                .unwrap_err()
                .to_string()
                .contains("timed out")
        );
    }
    #[test]
    fn limits_and_redacts_process_errors() {
        let sample=diagnostic(b"OP python\nFile C:\\Users\\name\\secret\nImportError: C:\\private\ncurl: (4) https://secrets\nOP mvtools\nImportError: missing module");
        assert_eq!(sample, "OP python\nOP mvtools\nImportError: missing module");
    }
    #[test]
    fn missing_corrupt_disable_and_remove() {
        let path = std::env::temp_dir().join(format!("op-component-{}", std::process::id()));
        fs::create_dir(&path).unwrap();
        let guard = Stage(path);
        let dir = guard.0.join(GPU.id);
        fs::create_dir(&dir).unwrap();
        fs::write(dir.join("enabled"), b"").unwrap();
        assert!(GPU.active(&guard.0).is_none());
        fs::write(dir.join(GPU.file), b"abc").unwrap();
        assert!(GPU.active(&guard.0).is_none());
        let pkg = Package {
            digest: "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
            ..GPU
        };
        assert!(pkg.active(&guard.0).is_some());
        pkg.disable(&guard.0, false).unwrap();
        assert!(pkg.active(&guard.0).is_none() && dir.join(pkg.file).exists());
        // A verified on-disk payload can be installed offline, without any global change.
        let plugin = Package {
            digest: pkg.digest,
            id: "test-plugin",
            ..FLOW
        };
        let local = guard.0.join(plugin.id);
        fs::create_dir(&local).unwrap();
        fs::write(local.join(plugin.file), b"abc").unwrap();
        install(&plugin, &guard.0).unwrap();
        assert!(plugin.active(&guard.0).is_some());
        plugin.disable(&guard.0, true).unwrap();
        assert!(plugin.active(&guard.0).is_none());
        pkg.disable(&guard.0, true).unwrap();
        assert!(!dir.join(pkg.file).exists());
    }
}
