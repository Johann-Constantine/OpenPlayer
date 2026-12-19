#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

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
    if std::env::args_os().nth(1).as_deref()
        == Some(std::ffi::OsStr::new("--openplayer-probe-motion"))
    {
        std::process::exit(if components::probe() { 0 } else { 1 });
    }
    if std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("--openplayer-probe-vs"))
    {
        std::process::exit(if components::probe_host() { 0 } else { 1 });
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
