//! The Win32 callback signals only. A single background worker coalesces
//! bursts, performs driver calls and publishes at most one pending report.
use openplayer_hardware::{Display, Hardware, windows as scanner};
use serde::Serialize;
use std::{
    sync::{
        Arc, Mutex, OnceLock,
        atomic::{AtomicU8, Ordering},
    },
    thread,
    time::{Duration, Instant},
};
use windows::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, WPARAM},
    Graphics::Gdi::{
        GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITOR_DEFAULTTONULL, MONITORINFO,
        MonitorFromWindow,
    },
    UI::{
        Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass},
        WindowsAndMessaging::*,
    },
};

const TOPOLOGY: u8 = 1;
const DEVICE: u8 = 2;
const FORCE: u8 = 4;
const STOP: u8 = 8;
// One native player host per process. No Rust heap pointer in the subclass.
static FLAGS: AtomicU8 = AtomicU8::new(0);
static WORKER: OnceLock<thread::Thread> = OnceLock::new();

fn signal(bits: u8) {
    FLAGS.fetch_or(bits, Ordering::Release);
    if let Some(t) = WORKER.get() {
        t.unpark();
    }
}

pub fn rescan() {
    signal(FORCE);
}

unsafe extern "system" fn notify(
    hwnd: HWND,
    msg: u32,
    w: WPARAM,
    l: LPARAM,
    id: usize,
    _: usize,
) -> LRESULT {
    match msg {
        WM_DISPLAYCHANGE | WM_DPICHANGED | WM_SETTINGCHANGE => signal(TOPOLOGY),
        WM_DEVICECHANGE | WM_POWERBROADCAST => signal(DEVICE),
        WM_NCDESTROY => unsafe {
            let _ = RemoveWindowSubclass(hwnd, Some(notify), id);
        },
        _ => {}
    }
    unsafe { DefSubclassProc(hwnd, msg, w, l) }
}

#[derive(Default, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Metrics {
    pub count: u64,
    pub initial_ms: f64,
    pub last_ms: f64,
    pub budgets: Vec<Option<[u64; 2]>>,
    pub memory: Option<[u64; 2]>,
    pub battery: Option<bool>,
    pub stale: bool,
}

pub struct Report {
    pub hardware: Hardware,
    pub displays: Vec<Display>,
    pub metrics: Metrics,
}

#[derive(Default)]
pub struct Discovery(Arc<Mutex<Option<Report>>>);

impl Drop for Discovery {
    fn drop(&mut self) {
        signal(STOP);
    }
}

impl Discovery {
    pub fn start(hwnd: HWND) -> std::io::Result<Self> {
        let service = Self::default();
        let pending = Arc::clone(&service.0);
        let worker = thread::Builder::new()
            .name("display-discovery".into())
            .spawn(move || {
                let mut hardware = Hardware::default();
                let mut scanner = scanner::DisplayScanner::default();
                let mut metrics = Metrics::default();
                let mut checked = Instant::now();
                let mut wait = Duration::ZERO;
                loop {
                    let deadline = Instant::now() + wait;
                    while FLAGS.load(Ordering::Acquire) == 0 && Instant::now() < deadline {
                        thread::park_timeout(deadline.saturating_duration_since(Instant::now()));
                    }
                    if FLAGS.load(Ordering::Acquire) != 0 {
                        // Bound coalescing time even if messages keep arriving.
                        thread::sleep(Duration::from_millis(250));
                    }
                    let flags = FLAGS.swap(0, Ordering::AcqRel);
                    if flags & STOP != 0 {
                        break;
                    }
                    let start = Instant::now();
                    if metrics.count == 0 || flags & FORCE != 0 {
                        hardware = scanner::scan(None);
                        checked = start;
                    } else if flags & DEVICE != 0 || checked.elapsed() >= Duration::from_secs(60) {
                        hardware = scanner::scan(Some(&hardware));
                        checked = start;
                    }
                    let displays = scanner.scan(&hardware, flags != 0);
                    let budgets = scanner.budgets();
                    metrics.budgets = hardware
                        .graphics
                        .iter()
                        .map(|a| {
                            budgets
                                .iter()
                                .find(|(id, _)| *id == a.luid)
                                .map(|(_, b)| *b)
                        })
                        .collect();
                    metrics.memory = budgets
                        .into_iter()
                        .map(|(_, b)| b)
                        .min_by_key(|[limit, used]| limit.saturating_sub(*used));
                    metrics.battery = scanner::on_battery();
                    metrics.stale = displays.is_empty();
                    metrics.count += 1;
                    metrics.last_ms = start.elapsed().as_secs_f64() * 1000.;
                    if metrics.count == 1 {
                        metrics.initial_ms = metrics.last_ms;
                    }
                    wait = Duration::from_secs(if metrics.stale { 2 } else { 10 });
                    // Discard a topology that changed in the middle of a scan.
                    if FLAGS.load(Ordering::Acquire) != 0 {
                        continue;
                    }
                    if let Ok(mut slot) = pending.lock() {
                        *slot = Some(Report {
                            hardware: hardware.clone(),
                            displays,
                            metrics: metrics.clone(),
                        });
                    }
                }
            })?;
        let _ = WORKER.set(worker.thread().clone());
        // Installed on the owning UI thread. Polling remains available on failure.
        if !unsafe { SetWindowSubclass(hwnd, Some(notify), 1, 0) }.as_bool() {
            eprintln!("Display notifications unavailable. Using periodic scans.");
        }
        Ok(service)
    }

    pub fn take(&self) -> Option<Report> {
        self.0.lock().ok()?.take()
    }
}

/// Recheck against the live desktop, since the cached topology may be stale.
/// Use an asynchronous move to avoid waiting for the window-owning thread.
pub fn recover(parent: isize, fullscreen: bool) {
    let hwnd = HWND(parent as *mut _);
    let Some(rect) = scanner::window_rect(parent) else {
        return;
    };
    if !unsafe { MonitorFromWindow(hwnd, MONITOR_DEFAULTTONULL) }
        .0
        .is_null()
    {
        return;
    }
    let monitor = unsafe { MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST) };
    let mut info = MONITORINFO {
        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    if !unsafe { GetMonitorInfoW(monitor, &mut info) }.as_bool() {
        return;
    }
    let r = if fullscreen {
        info.rcMonitor
    } else {
        info.rcWork
    };
    let (mut w, mut h) = (r.right - r.left, r.bottom - r.top);
    if !fullscreen {
        w = w.min(rect.2 - rect.0);
        h = h.min(rect.3 - rect.1);
    }
    unsafe {
        let _ = SetWindowPos(
            hwnd,
            None,
            r.left,
            r.top,
            w,
            h,
            SWP_NOACTIVATE | SWP_NOZORDER | SWP_ASYNCWINDOWPOS,
        );
    }
}
