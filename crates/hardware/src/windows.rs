mod compute;
mod identity;
mod inventory;
use crate::{Display, Hardware, Rect, protect_identities};
pub use inventory::scan;
use std::mem::size_of;
use windows::{
    Win32::{
        Devices::Display::*,
        Foundation::{ERROR_INSUFFICIENT_BUFFER, ERROR_SUCCESS, HWND, LPARAM, LUID, RECT},
        Graphics::{
            Dxgi::{Common::*, *},
            Gdi::{self, HDC, HMONITOR, MONITORINFOEXW},
        },
        System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS},
        UI::{
            HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI},
            WindowsAndMessaging::{GetWindowRect, IsIconic},
        },
    },
    core::{BOOL, Interface, PCWSTR},
};

pub fn on_battery() -> Option<bool> {
    let mut status = SYSTEM_POWER_STATUS::default();
    unsafe { GetSystemPowerStatus(&mut status) }.ok()?;
    match status.ACLineStatus {
        0 => Some(true),
        1 => Some(false),
        _ => None,
    }
}

pub fn window_rect(parent: isize) -> Option<Rect> {
    let hwnd = HWND(parent as *mut _);
    let mut r = RECT::default();
    if unsafe { IsIconic(hwnd) }.as_bool() {
        return None;
    }
    unsafe { GetWindowRect(hwnd, &mut r) }.ok()?;
    (r.right > r.left && r.bottom > r.top).then_some(Rect(r.left, r.top, r.right, r.bottom))
}

unsafe extern "system" fn collect(monitor: HMONITOR, _: HDC, _: *mut RECT, data: LPARAM) -> BOOL {
    // EnumDisplayMonitors is synchronous. The caller owns this Vec throughout.
    unsafe { &mut *(data.0 as *mut Vec<HMONITOR>) }.push(monitor);
    BOOL(1)
}

/// Owned on the discovery thread. A cached factory avoids loading a graphics
/// driver on each idle scan. Never cache a device or the output descriptors.
#[derive(Default)]
pub struct DisplayScanner {
    factory: Option<IDXGIFactory1>,
}

pub fn preferred_gpu(key: &str) -> Option<u64> {
    let mode = match key {
        "performance" => DXGI_GPU_PREFERENCE_HIGH_PERFORMANCE,
        "efficient" => DXGI_GPU_PREFERENCE_MINIMUM_POWER,
        _ => return None,
    };
    // SAFETY: the factory and returned COM references are owned in this scope.
    let factory = unsafe { CreateDXGIFactory1::<IDXGIFactory6>() }.ok()?;
    (0..)
        .map_while(|i| unsafe { factory.EnumAdapterByGpuPreference::<IDXGIAdapter1>(i, mode) }.ok())
        .find_map(|a| {
            let d = unsafe { a.GetDesc1() }.ok()?;
            (d.Flags & (DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 | DXGI_ADAPTER_FLAG_REMOTE.0 as u32)
                == 0)
                .then_some(
                    (d.AdapterLuid.HighPart as u32 as u64) << 32 | u64::from(d.AdapterLuid.LowPart),
                )
        })
}

impl DisplayScanner {
    pub fn budgets(&self) -> Vec<((i32, u32), [u64; 2])> {
        let Some(factory) = self.factory.as_ref() else {
            return vec![];
        };
        (0..)
            .map_while(|i| unsafe { factory.EnumAdapters1(i) }.ok())
            .filter_map(|a| {
                let desc = unsafe { a.GetDesc1() }.ok()?;
                if desc.Flags
                    & (DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 | DXGI_ADAPTER_FLAG_REMOTE.0 as u32)
                    != 0
                {
                    return None;
                }
                let mut info = DXGI_QUERY_VIDEO_MEMORY_INFO::default();
                let adapter = a.cast::<IDXGIAdapter3>().ok()?;
                unsafe {
                    adapter.QueryVideoMemoryInfo(0, DXGI_MEMORY_SEGMENT_GROUP_LOCAL, &mut info)
                }
                .ok()?;
                (info.Budget > 0).then_some((
                    (desc.AdapterLuid.HighPart, desc.AdapterLuid.LowPart),
                    [info.Budget >> 20, info.CurrentUsage.div_ceil(1 << 20)],
                ))
            })
            .collect()
    }

    pub fn scan(&mut self, hardware: &Hardware, notified: bool) -> Vec<Display> {
        if notified
            || !self
                .factory
                .as_ref()
                .is_some_and(|f| unsafe { f.IsCurrent() }.as_bool())
        {
            self.factory = unsafe { CreateDXGIFactory1::<IDXGIFactory1>() }.ok();
        }
        scan_displays(hardware, self.factory.as_ref())
    }
}

fn scan_displays(hardware: &Hardware, factory: Option<&IDXGIFactory1>) -> Vec<Display> {
    let mut monitors: Vec<HMONITOR> = vec![];
    if !unsafe {
        Gdi::EnumDisplayMonitors(
            None,
            None,
            Some(collect),
            LPARAM((&raw mut monitors) as isize),
        )
    }
    .as_bool()
    {
        return vec![];
    }
    let active = active_paths();
    let count = active.len();
    let paths: Vec<_> = active
        .into_iter()
        .filter_map(|p| Some((source_name(&p)?, p)))
        .collect();
    let outputs: Vec<_> = (0..)
        .map_while(|index| unsafe { factory?.EnumAdapters1(index) }.ok())
        .flat_map(|a| {
            let desc = unsafe { a.GetDesc1() }.ok();
            (0..)
                .map_while(move |i| unsafe { a.EnumOutputs(i) }.ok())
                .filter_map(move |o| {
                    Some((
                        desc?,
                        unsafe { o.cast::<IDXGIOutput6>().ok()?.GetDesc1() }.ok()?,
                    ))
                })
        })
        .collect();
    let mut displays = vec![];
    let mut matched = 0;
    for monitor in monitors {
        let mut info = MONITORINFOEXW::default();
        info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
        if !unsafe { Gdi::GetMonitorInfoW(monitor, &mut info.monitorInfo) }.as_bool() {
            continue;
        }
        let name = utf16(&info.szDevice);
        let matches: Vec<_> = paths
            .iter()
            .filter(|(source, _)| source.eq_ignore_ascii_case(&name))
            .map(|(_, p)| p)
            .collect();
        matched += matches.len();
        let mut x = 0;
        let mut y = 0;
        let dpi = unsafe { GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut x, &mut y) }
            .ok()
            .and((x > 0).then_some(x));
        let mirrored = matches.len() > 1;
        let output = outputs.iter().find(|(_, o)| o.Monitor == monitor);
        // No DisplayConfig in some remote sessions. Preserve the GDI desktop.
        for i in 0..matches.len().max(1) {
            let path = matches.get(i).copied();
            let adapter_id = path
                .map(|p| p.targetInfo.adapterId)
                .or_else(|| output.map(|(a, _)| a.AdapterLuid));
            let adapter_index = adapter_id.and_then(|id| {
                hardware
                    .graphics
                    .iter()
                    .position(|g| g.luid == (id.HighPart, id.LowPart))
            });
            let dxgi = outputs
                .iter()
                .find(|(a, o)| {
                    !mirrored && o.Monitor == monitor && Some(a.AdapterLuid) == adapter_id
                })
                .or_else(|| {
                    output.filter(|_| {
                        !mirrored
                            && outputs.iter().filter(|(_, o)| o.Monitor == monitor).count() == 1
                    })
                })
                .map(|(_, o)| o);
            let mut d = describe(path, dxgi, &info);
            d.monitor = monitor.0 as isize;
            d.mirrored = mirrored;
            d.adapter_index = adapter_index;
            d.adapter = adapter_index.map(|i| hardware.graphics[i].name.clone());
            d.dpi = dpi;
            displays.push(d);
        }
    }
    // A hot-plug between the two calls can leave only one member of a
    // mirrored pair. Wait for a consistent generation before using its key.
    if count != paths.len() || matched != count {
        return vec![];
    }
    protect_identities(&mut displays);
    displays
}

fn describe(
    path: Option<&DISPLAYCONFIG_PATH_INFO>,
    output: Option<&DXGI_OUTPUT_DESC1>,
    info: &MONITORINFOEXW,
) -> Display {
    let mode = path.and_then(|p| advanced_color(&p.targetInfo));
    let legacy = if mode.is_none() {
        path.and_then(|p| legacy_color(&p.targetInfo))
    } else {
        None
    };
    let pq = output.and_then(|o| match o.ColorSpace {
        DXGI_COLOR_SPACE_RGB_FULL_G2084_NONE_P2020 => Some(true),
        DXGI_COLOR_SPACE_RGB_FULL_G22_NONE_P709 => Some(false),
        _ => None,
    });
    let mut evidence = Display::default();
    evidence.color_evidence(
        mode.as_ref().map(|v| (v.flags, v.active_color_mode)),
        legacy.map(|l| l.0),
        pq,
    );
    let target = path.and_then(target_name);
    let (connector, external) =
        path.map_or((None, None), |p| connection(p.targetInfo.outputTechnology));
    let (key, manufacturer) = target
        .as_ref()
        .map(|t| identity::identify(&utf16(&t.monitorDevicePath), external == Some(false)))
        .unwrap_or_default();
    let bounds = info.monitorInfo.rcMonitor;
    let refresh = path
        .map(|p| p.targetInfo.refreshRate)
        .filter(|r| {
            r.Denominator > 0
                && (1.0..=1000.).contains(&(f64::from(r.Numerator) / f64::from(r.Denominator)))
        })
        .map(|r| [r.Numerator, r.Denominator]);
    let refresh_hz = refresh
        .map(|[n, d]| f64::from(n) / f64::from(d))
        .or_else(|| {
            let mut current = Gdi::DEVMODEW {
                dmSize: size_of::<Gdi::DEVMODEW>() as u16,
                ..Default::default()
            };
            (unsafe {
                Gdi::EnumDisplaySettingsW(
                    PCWSTR(info.szDevice.as_ptr()),
                    Gdi::ENUM_CURRENT_SETTINGS,
                    &mut current,
                )
            }
            .as_bool()
                && (2..=1000).contains(&current.dmDisplayFrequency))
            .then_some(f64::from(current.dmDisplayFrequency))
        });
    let peak_nits = output
        .map(|o| o.MaxLuminance)
        .filter(|n| (1.0..=10000.).contains(n))
        .map(|n| n.round() as u32);
    Display {
        key,
        manufacturer,
        name: target
            .as_ref()
            .map(|n| utf16(&n.monitorFriendlyDeviceName))
            .filter(|n| !n.is_empty())
            .unwrap_or_else(|| {
                if external == Some(false) {
                    "Built-in display".into()
                } else {
                    "Display".into()
                }
            }),
        connector,
        external,
        refresh_hz,
        refresh,

        peak_nits,
        bounds: Rect(bounds.left, bounds.top, bounds.right, bounds.bottom),
        width: bounds.right.abs_diff(bounds.left),
        height: bounds.bottom.abs_diff(bounds.top),
        preferred: path.and_then(|p| preferred(&p.targetInfo)),
        rotation: path
            .map(|p| p.targetInfo.rotation.0)
            .filter(|r| (1..=4).contains(r))
            .map(|r| (r as u32 - 1) * 90),
        bits: mode
            .map(|m| m.bits_per_color_channel)
            .or(legacy.map(|v| v.1))
            .filter(|v| (6..=16).contains(v))
            .or_else(|| {
                output
                    .map(|o| o.BitsPerColor)
                    .filter(|v| (6..=16).contains(v))
            }),
        color_space: output.and_then(|o| match o.ColorSpace {
            DXGI_COLOR_SPACE_RGB_FULL_G2084_NONE_P2020 => Some("RGB PQ / BT.2020"),
            DXGI_COLOR_SPACE_RGB_FULL_G22_NONE_P709 => Some("RGB G22 / BT.709"),
            DXGI_COLOR_SPACE_RGB_FULL_G10_NONE_P709 => Some("RGB linear / BT.709"),
            _ => None,
        }),
        white_nits: path.and_then(|p| white(&p.targetInfo)),
        min_nits: output
            .map(|o| o.MinLuminance)
            .filter(|n| *n >= 0. && peak_nits.is_some_and(|peak| *n < peak as f32)),
        primaries: output.and_then(|o| {
            let p = [o.RedPrimary, o.GreenPrimary, o.BluePrimary];
            p.iter()
                .all(|&[x, y]| x > 0. && y > 0. && x + y <= 1.001)
                .then_some(p)
        }),
        ..evidence
    }
}

fn preferred(t: &DISPLAYCONFIG_PATH_TARGET_INFO) -> Option<[u32; 2]> {
    let mut r = DISPLAYCONFIG_TARGET_PREFERRED_MODE {
        header: header::<DISPLAYCONFIG_TARGET_PREFERRED_MODE>(
            DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_PREFERRED_MODE,
            t.adapterId,
            t.id,
        ),
        ..Default::default()
    };
    (unsafe { DisplayConfigGetDeviceInfo(&mut r.header) } == 0 && r.width > 0 && r.height > 0)
        .then_some([r.width, r.height])
}

fn white(t: &DISPLAYCONFIG_PATH_TARGET_INFO) -> Option<u32> {
    let mut r = DISPLAYCONFIG_SDR_WHITE_LEVEL {
        header: header::<DISPLAYCONFIG_SDR_WHITE_LEVEL>(
            DISPLAYCONFIG_DEVICE_INFO_GET_SDR_WHITE_LEVEL,
            t.adapterId,
            t.id,
        ),
        ..Default::default()
    };
    if unsafe { DisplayConfigGetDeviceInfo(&mut r.header) } != 0 {
        return None;
    }
    // Windows uses 1000 units per 80 cd/m².
    let nits = (r.SDRWhiteLevel as f64 * 0.08).round() as u32;
    (80..=1000).contains(&nits).then_some(nits)
}

fn adapters() -> impl Iterator<Item = IDXGIAdapter1> {
    let factory = unsafe { CreateDXGIFactory1::<IDXGIFactory1>() }.ok();
    (0..).map_while(move |index| unsafe { factory.as_ref()?.EnumAdapters1(index).ok() })
}
fn active_paths() -> Vec<DISPLAYCONFIG_PATH_INFO> {
    const FLAGS: QUERY_DISPLAY_CONFIG_FLAGS = QDC_ONLY_ACTIVE_PATHS;
    for _ in 0..3 {
        let (mut paths, mut modes) = (0, 0);
        if unsafe { GetDisplayConfigBufferSizes(FLAGS, &mut paths, &mut modes) } != ERROR_SUCCESS {
            break;
        }
        let mut path_data = vec![DISPLAYCONFIG_PATH_INFO::default(); paths as usize];
        let mut mode_data = vec![DISPLAYCONFIG_MODE_INFO::default(); modes as usize];
        let status = unsafe {
            QueryDisplayConfig(
                FLAGS,
                &mut paths,
                path_data.as_mut_ptr(),
                &mut modes,
                mode_data.as_mut_ptr(),
                None,
            )
        };
        if status == ERROR_SUCCESS {
            path_data.truncate(paths as usize);
            return path_data;
        }
        if status != ERROR_INSUFFICIENT_BUFFER {
            break;
        }
    }
    Vec::new()
}

fn source_name(path: &DISPLAYCONFIG_PATH_INFO) -> Option<String> {
    let mut request = DISPLAYCONFIG_SOURCE_DEVICE_NAME {
        header: header::<DISPLAYCONFIG_SOURCE_DEVICE_NAME>(
            DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME,
            path.sourceInfo.adapterId,
            path.sourceInfo.id,
        ),
        ..Default::default()
    };
    (unsafe { DisplayConfigGetDeviceInfo(&mut request.header) } == 0)
        .then(|| utf16(&request.viewGdiDeviceName))
}

fn target_name(path: &DISPLAYCONFIG_PATH_INFO) -> Option<DISPLAYCONFIG_TARGET_DEVICE_NAME> {
    let mut request = DISPLAYCONFIG_TARGET_DEVICE_NAME {
        header: header::<DISPLAYCONFIG_TARGET_DEVICE_NAME>(
            DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME,
            path.targetInfo.adapterId,
            path.targetInfo.id,
        ),
        ..Default::default()
    };
    (unsafe { DisplayConfigGetDeviceInfo(&mut request.header) } == 0).then_some(request)
}

// Windows 11's DISPLAYCONFIG_GET_ADVANCED_COLOR_INFO_2 is absent from the
// generated bindings. Layout and request type come from the Windows SDK wingdi.h.
#[repr(C)]
struct AdvancedColorInfo {
    header: DISPLAYCONFIG_DEVICE_INFO_HEADER,
    flags: u32,
    color_encoding: i32,
    bits_per_color_channel: u32,
    active_color_mode: i32,
}

fn legacy_color(t: &DISPLAYCONFIG_PATH_TARGET_INFO) -> Option<(u32, u32)> {
    let mut q = DISPLAYCONFIG_GET_ADVANCED_COLOR_INFO {
        header: header::<DISPLAYCONFIG_GET_ADVANCED_COLOR_INFO>(
            DISPLAYCONFIG_DEVICE_INFO_GET_ADVANCED_COLOR_INFO,
            t.adapterId,
            t.id,
        ),
        ..Default::default()
    };
    // SAFETY: query a sized SDK struct, then read its u32 flag union on success.
    unsafe {
        if DisplayConfigGetDeviceInfo(&mut q.header) != 0 {
            return None;
        }
        Some((q.Anonymous.value, q.bitsPerColorChannel))
    }
}

fn advanced_color(target: &DISPLAYCONFIG_PATH_TARGET_INFO) -> Option<AdvancedColorInfo> {
    let mut request = AdvancedColorInfo {
        header: header::<AdvancedColorInfo>(
            DISPLAYCONFIG_DEVICE_INFO_TYPE(15),
            target.adapterId,
            target.id,
        ),
        flags: 0,
        color_encoding: 0,
        bits_per_color_channel: 0,
        active_color_mode: 0,
    };
    (unsafe { DisplayConfigGetDeviceInfo(&mut request.header) } == 0).then_some(request)
}

fn header<T>(
    kind: DISPLAYCONFIG_DEVICE_INFO_TYPE,
    adapter_id: LUID,
    id: u32,
) -> DISPLAYCONFIG_DEVICE_INFO_HEADER {
    DISPLAYCONFIG_DEVICE_INFO_HEADER {
        r#type: kind,
        size: size_of::<T>() as u32,
        adapterId: adapter_id,
        id,
    }
}

fn connection(
    technology: DISPLAYCONFIG_VIDEO_OUTPUT_TECHNOLOGY,
) -> (Option<&'static str>, Option<bool>) {
    match technology {
        DISPLAYCONFIG_OUTPUT_TECHNOLOGY_HDMI => (Some("HDMI"), Some(true)),
        DISPLAYCONFIG_OUTPUT_TECHNOLOGY_DISPLAYPORT_EXTERNAL => (Some("DisplayPort"), Some(true)),
        DISPLAYCONFIG_OUTPUT_TECHNOLOGY_DISPLAYPORT_USB_TUNNEL => {
            (Some("USB-tunneled DisplayPort"), Some(true))
        }
        DISPLAYCONFIG_OUTPUT_TECHNOLOGY_DISPLAYPORT_EMBEDDED => {
            (Some("Embedded DisplayPort"), Some(false))
        }
        DISPLAYCONFIG_OUTPUT_TECHNOLOGY_INTERNAL | DISPLAYCONFIG_OUTPUT_TECHNOLOGY_LVDS => {
            (Some("Internal"), Some(false))
        }
        DISPLAYCONFIG_OUTPUT_TECHNOLOGY_DVI => (Some("DVI"), Some(true)),
        DISPLAYCONFIG_OUTPUT_TECHNOLOGY_HD15 => (Some("VGA"), Some(true)),
        DISPLAYCONFIG_OUTPUT_TECHNOLOGY_INDIRECT_WIRED => (Some("Indirect wired"), Some(true)),
        DISPLAYCONFIG_OUTPUT_TECHNOLOGY_INDIRECT_VIRTUAL => (Some("Virtual"), None),
        DISPLAYCONFIG_OUTPUT_TECHNOLOGY_MIRACAST => (Some("Miracast"), Some(true)),
        DISPLAYCONFIG_OUTPUT_TECHNOLOGY_UDI_EXTERNAL => (Some("UDI"), Some(true)),
        DISPLAYCONFIG_OUTPUT_TECHNOLOGY_UDI_EMBEDDED => (Some("Embedded UDI"), Some(false)),
        _ => (None, None),
    }
}

fn utf16(value: &[u16]) -> String {
    String::from_utf16_lossy(value.split(|unit| *unit == 0).next().unwrap_or_default())
}
