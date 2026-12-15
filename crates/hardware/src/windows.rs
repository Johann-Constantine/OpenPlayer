use crate::{Display, DisplayConnection, Displays, GraphicsAdapter, Hardware};
use std::mem::size_of;
use windows::{
    Win32::{
        Devices::Display::*,
        Foundation::{ERROR_INSUFFICIENT_BUFFER, ERROR_SUCCESS, LUID},
        Graphics::{
            DXCore::{
                DXCoreCreateAdapterFactory, IDXCoreAdapter, IDXCoreAdapterFactory, IsIntegrated,
            },
            Dxgi::{Common::DXGI_COLOR_SPACE_RGB_FULL_G2084_NONE_P2020, *},
            Gdi::{self, HMONITOR, MONITORINFOEXW},
        },
        System::Registry::{HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ, RegGetValueW},
    },
    core::{Interface, PCWSTR, w},
};

// Match the DXGI LUID rather than guessing from the vendor or video memory.
// Older drivers can omit this DXCore property.
fn is_integrated(factory: &IDXCoreAdapterFactory, luid: LUID) -> Option<bool> {
    let adapter: IDXCoreAdapter = unsafe { factory.GetAdapterByLuid(&luid) }.ok()?;
    let mut value = 0u8;
    // DXCore exposes this property as a one-byte C++ bool.
    unsafe { adapter.GetProperty(IsIntegrated, size_of::<u8>(), (&raw mut value).cast()) }.ok()?;
    Some(value != 0)
}

pub fn scan() -> Hardware {
    let factory = unsafe { DXCoreCreateAdapterFactory::<IDXCoreAdapterFactory>() }.ok();
    Hardware {
        cpu: cpu_name().unwrap_or_else(|| std::env::consts::ARCH.into()),
        logical_cores: std::thread::available_parallelism().map_or(1, |count| count.get()),
        graphics: adapters()
            .filter_map(|adapter| {
                let desc = unsafe { adapter.GetDesc1() }.ok()?;
                Some(GraphicsAdapter {
                    name: utf16(&desc.Description),
                    integrated: factory
                        .as_ref()
                        .and_then(|f| is_integrated(f, desc.AdapterLuid)),
                    software: desc.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 != 0,
                })
            })
            .collect(),
    }
}

pub fn scan_displays(window_handle: isize) -> Displays {
    let paths = active_paths();
    let connected = paths
        .iter()
        .map(|path| {
            let name = target_name(path)
                .map(|name| utf16(&name.monitorFriendlyDeviceName))
                .filter(|name| !name.is_empty())
                .or_else(|| source_name(path))
                .unwrap_or_else(|| "Display".into());
            let (connector, external) = connection(path.targetInfo.outputTechnology);
            DisplayConnection {
                name,
                connector,
                external,
            }
        })
        .collect();
    Displays {
        active: active_display(window_handle, &paths),
        connected,
    }
}

fn active_display(window_handle: isize, paths: &[DISPLAYCONFIG_PATH_INFO]) -> Option<Display> {
    use windows::Win32::Foundation::HWND;

    // The window is owned by the desktop process. These functions query the monitor
    // and do not retain the HWND after the snapshot.
    let monitor = unsafe {
        Gdi::MonitorFromWindow(HWND(window_handle as *mut _), Gdi::MONITOR_DEFAULTTONEAREST)
    };
    let mut info = MONITORINFOEXW::default();
    info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
    if !unsafe { Gdi::GetMonitorInfoW(monitor, &mut info.monitorInfo) }.as_bool() {
        return None;
    }

    let gdi_name = utf16(&info.szDevice);
    let mut matching = paths
        .iter()
        .filter(|path| source_name(path).as_deref() == Some(&gdi_name));
    let path = matching.next();
    let cloned = matching.next().is_some();
    let output = output_for_monitor(monitor);
    let mode = path.and_then(|path| advanced_color(&path.targetInfo));
    let hdr_active = !cloned
        && mode.as_ref().map_or_else(
            || {
                output.as_ref().is_some_and(|desc| {
                    desc.ColorSpace == DXGI_COLOR_SPACE_RGB_FULL_G2084_NONE_P2020
                })
            },
            |mode| mode.active_color_mode == 2,
        );

    let target = path.and_then(target_name);
    let (connector, external) = path.map_or((None, None), |path| {
        connection(path.targetInfo.outputTechnology)
    });
    let rect = info.monitorInfo.rcMonitor;
    let refresh_hz = path
        .map(|path| path.targetInfo.refreshRate)
        .filter(|rate| rate.Numerator > 0 && rate.Denominator > 0)
        .map(|rate| f64::from(rate.Numerator) / f64::from(rate.Denominator))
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
                && current.dmDisplayFrequency > 1)
                .then_some(f64::from(current.dmDisplayFrequency))
        });

    Some(Display {
        id: target
            .as_ref()
            .map(|name| utf16(&name.monitorDevicePath))
            .filter(|name| !name.is_empty())
            .unwrap_or_else(|| gdi_name.clone()),
        name: target
            .as_ref()
            .map(|name| utf16(&name.monitorFriendlyDeviceName))
            .filter(|name| !name.is_empty())
            .unwrap_or(gdi_name),
        width: (rect.right - rect.left).max(0) as u32,
        height: (rect.bottom - rect.top).max(0) as u32,
        refresh_hz,
        connector,
        external,
        hdr_supported: mode
            .as_ref()
            .map(|mode| mode.flags & (1 << 4) != 0)
            .or(hdr_active.then_some(true)),
        hdr_active,
        wide_gamut: mode.map(|mode| mode.flags & (1 << 6) != 0),
        peak_nits: output.as_ref().and_then(|desc| {
            (desc.MaxLuminance.is_finite() && desc.MaxLuminance > 0.0)
                .then(|| desc.MaxLuminance.round() as u32)
        }),
        primaries: output.as_ref().and_then(|desc| {
            let primaries = [desc.RedPrimary, desc.GreenPrimary, desc.BluePrimary];
            primaries
                .iter()
                .flatten()
                .all(|value| *value > 0.0 && *value <= 1.0)
                .then_some(primaries)
        }),
    })
}

fn cpu_name() -> Option<String> {
    let mut name = [0u16; 128];
    let mut bytes = size_of::<[u16; 128]>() as u32;
    let status = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            w!(r"HARDWARE\DESCRIPTION\System\CentralProcessor\0"),
            w!("ProcessorNameString"),
            RRF_RT_REG_SZ,
            None,
            Some(name.as_mut_ptr().cast()),
            Some(&mut bytes),
        )
    };
    (status == ERROR_SUCCESS).then(|| utf16(&name).trim().to_owned())
}

fn adapters() -> impl Iterator<Item = IDXGIAdapter1> {
    let factory = unsafe { CreateDXGIFactory1::<IDXGIFactory1>() }.ok();
    (0..).map_while(move |index| unsafe { factory.as_ref()?.EnumAdapters1(index).ok() })
}

fn output_for_monitor(monitor: HMONITOR) -> Option<DXGI_OUTPUT_DESC1> {
    adapters()
        .flat_map(|adapter| {
            (0..).map_while(move |index| unsafe { adapter.EnumOutputs(index).ok() })
        })
        .filter_map(|output| unsafe { output.cast::<IDXGIOutput6>().ok()?.GetDesc1().ok() })
        .find(|desc| desc.Monitor == monitor)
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
        _ => (None, None),
    }
}

fn utf16(value: &[u16]) -> String {
    String::from_utf16_lossy(value.split(|unit| *unit == 0).next().unwrap_or_default())
}
