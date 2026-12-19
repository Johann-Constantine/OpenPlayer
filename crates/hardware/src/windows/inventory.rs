//! Probe only on a new adapter/driver or explicit refresh. Release temporary
//! devices immediately, especially on switchable-graphics laptops.
use super::{adapters, utf16};
use crate::{DecodeSupport, GraphicsAdapter, Hardware};
use std::mem::size_of;
use windows::{
    Win32::{
        Foundation::ERROR_SUCCESS,
        Graphics::{
            DXCore::{
                DXCoreAdapterProperty, DXCoreCreateAdapterFactory, DriverVersion, IDXCoreAdapter,
                IDXCoreAdapterFactory, IsDetachable, IsIntegrated,
            },
            Direct3D::D3D_DRIVER_TYPE_UNKNOWN,
            Direct3D11::*,
            Dxgi::{
                Common::{DXGI_FORMAT_NV12, DXGI_FORMAT_P010},
                *,
            },
        },
        System::{
            Registry::{HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ, RegGetValueW},
            SystemInformation::{
                GetLogicalProcessorInformation, RelationProcessorCore,
                SYSTEM_LOGICAL_PROCESSOR_INFORMATION,
            },
            Threading::{ALL_PROCESSOR_GROUPS, GetActiveProcessorCount},
        },
    },
    core::{Interface, PCWSTR, w},
};

fn cpu_string(field: PCWSTR) -> Option<String> {
    let mut buf = [0u16; 128];
    let mut bytes = size_of::<[u16; 128]>() as u32;
    let status = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            w!(r"HARDWARE\DESCRIPTION\System\CentralProcessor\0"),
            field,
            RRF_RT_REG_SZ,
            None,
            Some(buf.as_mut_ptr().cast()),
            Some(&mut bytes),
        )
    };
    (status == ERROR_SUCCESS).then(|| utf16(&buf).trim().to_owned())
}

fn cores(logical: usize) -> Option<usize> {
    // This API only describes the calling processor group.
    if logical > 64 {
        return None;
    }
    let mut bytes = 0;
    let _ = unsafe { GetLogicalProcessorInformation(None, &mut bytes) };
    let len = bytes as usize / size_of::<SYSTEM_LOGICAL_PROCESSOR_INFORMATION>();
    if len == 0 || len > 4096 {
        return None;
    }
    let mut items = vec![SYSTEM_LOGICAL_PROCESSOR_INFORMATION::default(); len];
    bytes = std::mem::size_of_val(&*items) as u32;
    unsafe { GetLogicalProcessorInformation(Some(items.as_mut_ptr()), &mut bytes) }.ok()?;
    items.truncate(bytes as usize / size_of::<SYSTEM_LOGICAL_PROCESSOR_INFORMATION>());
    let mut count = 0;
    let mut processors = 0;
    for item in items
        .iter()
        .filter(|x| x.Relationship == RelationProcessorCore)
    {
        processors += item.ProcessorMask.count_ones() as usize;
        count += 1;
    }
    (count > 0 && processors == logical).then_some(count)
}

fn flag(adapter: &IDXCoreAdapter, property: DXCoreAdapterProperty) -> Option<bool> {
    // DXCore's boolean properties are one-byte C++ bools.
    let mut value = 0u8;
    unsafe { adapter.GetProperty(property, 1, (&raw mut value).cast()) }.ok()?;
    Some(value != 0)
}

fn version(adapter: &IDXCoreAdapter) -> Option<String> {
    let mut v = 0u64;
    unsafe { adapter.GetProperty(DriverVersion, 8, (&raw mut v).cast()) }.ok()?;
    (v != 0).then(|| {
        format!(
            "{}.{}.{}.{}",
            v >> 48,
            v >> 32 & 65535,
            v >> 16 & 65535,
            v & 65535
        )
    })
}

pub fn scan(previous: Option<&Hardware>) -> Hardware {
    let factory = unsafe { DXCoreCreateAdapterFactory::<IDXCoreAdapterFactory>() }.ok();
    let logical = unsafe { GetActiveProcessorCount(ALL_PROCESSOR_GROUPS) } as usize;
    let mut hardware = previous.map_or_else(
        || Hardware {
            cpu: cpu_string(w!("ProcessorNameString")).unwrap_or_else(|| "Unknown".into()),
            manufacturer: cpu_string(w!("VendorIdentifier")),
            instructions: instruction_sets(),
            logical_cores: logical,
            physical_cores: cores(logical),
            architecture: std::env::consts::ARCH,
            graphics: vec![],
        },
        Clone::clone,
    );
    let mut probe_compute = previous.is_none();
    hardware.graphics = adapters()
        .filter_map(|adapter| {
            let desc = unsafe { adapter.GetDesc1() }.ok()?;
            let core: Option<IDXCoreAdapter> = factory
                .as_ref()
                .and_then(|f| unsafe { f.GetAdapterByLuid(&desc.AdapterLuid) }.ok());
            let mut gpu = GraphicsAdapter {
                name: utf16(&desc.Description),
                vendor: match desc.VendorId {
                    0x8086 => Some("Intel"),
                    0x10de => Some("NVIDIA"),
                    0x1002 | 0x1022 => Some("AMD"),
                    0x1414 => Some("Microsoft"),
                    0x5143 => Some("Qualcomm"),
                    _ => None,
                },
                vendor_id: desc.VendorId,
                device_id: desc.DeviceId,
                dedicated_mib: desc.DedicatedVideoMemory >> 20,
                shared_mib: desc.SharedSystemMemory >> 20,
                software: desc.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 != 0,
                remote: desc.Flags & DXGI_ADAPTER_FLAG_REMOTE.0 as u32 != 0,
                luid: (desc.AdapterLuid.HighPart, desc.AdapterLuid.LowPart),
                integrated: core.as_ref().and_then(|c| flag(c, IsIntegrated)),
                detachable: core.as_ref().and_then(|c| flag(c, IsDetachable)),
                driver: core.as_ref().and_then(version),
                ..Default::default()
            };
            if let Some(cached) = previous.and_then(|old| {
                old.graphics.iter().find(|g| {
                    g.luid == gpu.luid
                        && g.driver == gpu.driver
                        && g.vendor_id == gpu.vendor_id
                        && g.device_id == gpu.device_id
                        && g.software == gpu.software
                        && g.remote == gpu.remote
                })
            }) {
                gpu.feature_level.clone_from(&cached.feature_level);
                gpu.decode.clone_from(&cached.decode);
                gpu.d3d12 = cached.d3d12;
                gpu.cuda = cached.cuda;
                gpu.vulkan.clone_from(&cached.vulkan);
                gpu.optical_flow_api = cached.optical_flow_api;
            } else if !gpu.software {
                probe_compute = true;
                probe(&adapter, &mut gpu);
                use windows::Win32::Graphics::{
                    Direct3D::D3D_FEATURE_LEVEL_11_0,
                    Direct3D12::{D3D12CreateDevice, ID3D12Device},
                };
                gpu.d3d12 = Some(
                    unsafe {
                        D3D12CreateDevice::<_, ID3D12Device>(
                            &adapter,
                            D3D_FEATURE_LEVEL_11_0,
                            std::ptr::null_mut(),
                        )
                    }
                    .is_ok(),
                );
            }
            Some(gpu)
        })
        .collect();
    if probe_compute {
        for gpu in &mut hardware.graphics {
            gpu.cuda = None;
            gpu.vulkan = None;
            gpu.optical_flow_api = false;
        }
        super::compute::scan(&mut hardware.graphics);
    }
    hardware
}

fn instruction_sets() -> Vec<&'static str> {
    #[cfg(target_arch = "x86_64")]
    {
        macro_rules! features {
            ($($f:tt),*) => {[$(($f,std::is_x86_feature_detected!($f))),*].into_iter().filter_map(|(name,ok)|ok.then_some(name)).collect()};
        }
        features!(
            "sse4.1", "sse4.2", "avx", "avx2", "fma", "avx512f", "avx512bw"
        )
    }
    #[cfg(not(target_arch = "x86_64"))]
    Vec::new()
}

const MPEG2_AND_1: windows::core::GUID = D3D11_DECODER_PROFILE_MPEG2and1_VLD;
fn probe(adapter: &IDXGIAdapter1, gpu: &mut GraphicsAdapter) {
    let mut device = None;
    let mut level = Default::default();
    // Explicit adapter + UNKNOWN never asks Windows to choose a different device.
    if unsafe {
        D3D11CreateDevice(
            adapter,
            D3D_DRIVER_TYPE_UNKNOWN,
            Default::default(),
            D3D11_CREATE_DEVICE_FLAG(0),
            None,
            D3D11_SDK_VERSION,
            Some(&mut device),
            Some(&mut level),
            None,
        )
    }
    .is_err()
    {
        return;
    }
    gpu.feature_level = Some(format!("{}.{}", level.0 >> 12, (level.0 >> 8) & 15));
    let Some(video) = device.and_then(|d| d.cast::<ID3D11VideoDevice>().ok()) else {
        return;
    };
    let count = unsafe { video.GetVideoDecoderProfileCount() };
    let mut results = vec![];
    for index in 0..count.min(256) {
        let Ok(id) = (unsafe { video.GetVideoDecoderProfile(index) }) else {
            continue;
        };
        let (profile, eight, ten) = match id {
            D3D11_DECODER_PROFILE_H264_VLD_NOFGT => ("H.264 AVC VLD", true, false),
            D3D11_DECODER_PROFILE_HEVC_VLD_MAIN => ("HEVC Main", true, false),
            D3D11_DECODER_PROFILE_HEVC_VLD_MAIN10 => ("HEVC Main 10", false, true),
            D3D11_DECODER_PROFILE_AV1_VLD_PROFILE0 => ("AV1 Main", true, true),
            D3D11_DECODER_PROFILE_VP9_VLD_PROFILE0 => ("VP9 Profile 0", true, false),
            D3D11_DECODER_PROFILE_VP9_VLD_10BIT_PROFILE2 => ("VP9 Profile 2", false, true),
            D3D11_DECODER_PROFILE_MPEG2_VLD | MPEG2_AND_1 => ("MPEG-2 VLD", true, false),
            D3D11_DECODER_PROFILE_VC1_D2010 => ("VC-1", true, false),
            _ => continue,
        };
        for (eligible, format, dxgi) in [
            (eight, "NV12", DXGI_FORMAT_NV12),
            (ten, "P010", DXGI_FORMAT_P010),
        ] {
            if !eligible
                || !unsafe { video.CheckVideoDecoderFormat(&id, dxgi) }.is_ok_and(|v| v.as_bool())
            {
                continue;
            }
            let sizes = [[1280, 720], [1920, 1080], [3840, 2160], [7680, 4320]]
                .into_iter()
                .filter(|&[w, h]| {
                    let desc = D3D11_VIDEO_DECODER_DESC {
                        Guid: id,
                        SampleWidth: w,
                        SampleHeight: h,
                        OutputFormat: dxgi,
                    };
                    unsafe { video.GetVideoDecoderConfigCount(&desc) }.is_ok_and(|n| n > 0)
                })
                .collect();
            let support = DecodeSupport {
                profile,
                format,
                sizes,
            };
            if !results.contains(&support) {
                results.push(support);
            }
        }
    }
    gpu.decode = Some(results);
}
