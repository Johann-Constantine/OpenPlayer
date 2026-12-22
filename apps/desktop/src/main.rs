#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

#[cfg(any(windows, test))]
mod export;

#[cfg(windows)]
fn ffmpeg() -> Result<std::path::PathBuf, String> {
    let binary = std::env::current_exe()
        .map_err(|_| "Cannot locate the application folder")?
        .with_file_name("ffmpeg.exe");
    if !components::verify(
        &binary,
        "deb13419085b6467d2dc8893313acb50b4dcbad79b1528ae53c9ae9f811d9e51",
    ) {
        return Err("The verified FFmpeg tool is missing or damaged. Repair OpenPlayer with the Beta 2 installer.".into());
    }
    Ok(binary)
}
#[cfg(windows)]
mod benchmark;
#[cfg(windows)]
mod components;
#[cfg(windows)]
mod discovery;
#[cfg(windows)]
mod windows_app;

#[cfg(any(windows, test))]
mod media_files;
#[cfg(any(windows, test))]
mod watch_player;

#[cfg(windows)]
fn main() {
    if std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("--mcp-stdio")) {
        std::process::exit(windows_app::extensions::stdio());
    }
    if std::env::args_os().nth(1).as_deref()
        == Some(std::ffi::OsStr::new("--openplayer-probe-motion"))
    {
        std::process::exit(if components::probe() { 0 } else { 1 });
    }
    if std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("--openplayer-probe-vs"))
    {
        std::process::exit(if components::probe_host() { 0 } else { 1 });
    }
    #[cfg(feature = "distribution")]
    if tauri::webview_version().is_err() {
        use windows::{
            Win32::UI::{
                Shell::ShellExecuteW,
                WindowsAndMessaging::{
                    IDYES, MB_ICONINFORMATION, MB_YESNO, MessageBoxW, SW_SHOWNORMAL,
                },
            },
            core::w,
        };
        // SAFETY: no owner or borrowed dynamic strings, only static UTF-16 literals.
        unsafe {
            if MessageBoxW(
                None,
                w!(
                    "OpenPlayer needs Microsoft Edge WebView2 Runtime. Open Microsoft’s Evergreen download page? Install the runtime, then reopen OpenPlayer."
                ),
                w!("OpenPlayer"),
                MB_ICONINFORMATION | MB_YESNO,
            ) == IDYES
            {
                let _ = ShellExecuteW(
                    None,
                    w!("open"),
                    w!("https://developer.microsoft.com/microsoft-edge/webview2/"),
                    None,
                    None,
                    SW_SHOWNORMAL,
                );
            }
        }
        return;
    }
    components::activate_host();
    windows_app::run();
}

#[cfg(not(windows))]
fn main() {
    eprintln!("The OpenPlayer Phase 1 desktop target is Windows 11 x64.");
}

#[cfg(all(windows, test))]
mod windows_smoke;
