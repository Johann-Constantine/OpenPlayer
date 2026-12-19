//! Optional local driver probes. No compute contexts or workloads.
use crate::GraphicsAdapter;
use ash::vk;
use libloading::os::windows::Library;

pub fn scan(adapters: &mut [GraphicsAdapter]) {
    if adapters.iter().any(|g| g.local()) {
        let _ = vulkan(adapters);
    }
    if adapters.iter().any(|g| g.local() && g.vendor_id == 0x10de) {
        let _ = cuda(adapters);
    }
}

fn vulkan(adapters: &mut [GraphicsAdapter]) -> Option<()> {
    // SAFETY: Vulkan 1.1 exposes the ID extension in core. No opaque handle
    // survives the instance. Only query physical devices with valid LUIDs.
    unsafe {
        let mut dir = [0u16; 512];
        let n =
            windows::Win32::System::SystemInformation::GetSystemDirectoryW(Some(&mut dir)) as usize;
        if n == 0 || n >= dir.len() {
            return None;
        }
        let loader =
            std::path::PathBuf::from(String::from_utf16(&dir[..n]).ok()?).join("vulkan-1.dll");
        let entry = ash::Entry::load_from(loader).ok()?;
        if entry.try_enumerate_instance_version().ok()?? < vk::API_VERSION_1_1 {
            return None;
        }
        let app = vk::ApplicationInfo::default().api_version(vk::API_VERSION_1_1);
        let instance = entry
            .create_instance(
                &vk::InstanceCreateInfo::default().application_info(&app),
                None,
            )
            .ok()?;
        for device in instance.enumerate_physical_devices().unwrap_or_default() {
            let mut id = vk::PhysicalDeviceIDProperties::default();
            let mut props = vk::PhysicalDeviceProperties2::default().push_next(&mut id);
            instance.get_physical_device_properties2(device, &mut props);
            let version = props.properties.api_version;
            if id.device_luid_valid != 0
                && let Some(g) = adapters
                    .iter_mut()
                    .find(|g| g.local() && g.id() == u64::from_le_bytes(id.device_luid))
            {
                g.vulkan = Some(format!(
                    "{}.{}.{}",
                    vk::api_version_major(version),
                    vk::api_version_minor(version),
                    vk::api_version_patch(version)
                ));
            }
        }
        instance.destroy_instance(None);
    }
    Some(())
}

fn cuda(adapters: &mut [GraphicsAdapter]) -> Option<()> {
    // SAFETY: system-only DLL search, CUDA driver API signatures. No CUDA
    // allocations. Nonzero results are inconclusive on hybrid systems.
    unsafe {
        const SYSTEM32: u32 = 0x800;
        let cuda = Library::load_with_flags("nvcuda.dll", SYSTEM32).ok()?;
        let init = cuda
            .get::<unsafe extern "system" fn(u32) -> i32>(b"cuInit\0")
            .ok()?;
        let count = cuda
            .get::<unsafe extern "system" fn(*mut i32) -> i32>(b"cuDeviceGetCount\0")
            .ok()?;
        let get = cuda
            .get::<unsafe extern "system" fn(*mut i32, i32) -> i32>(b"cuDeviceGet\0")
            .ok()?;
        let luid = cuda
            .get::<unsafe extern "system" fn(*mut u8, *mut u32, i32) -> i32>(b"cuDeviceGetLuid\0")
            .ok()?;
        let flow = Library::load_with_flags("nvofapi64.dll", SYSTEM32)
            .ok()
            .is_some_and(|x| {
                x.get::<unsafe extern "system" fn(u32, *mut std::ffi::c_void) -> i32>(
                    b"NvOFAPICreateInstanceCuda\0",
                )
                .is_ok()
            });
        let mut n = 0;
        if init(0) != 0 || count(&mut n) != 0 {
            return None;
        }
        for i in 0..n.min(64) {
            let (mut dev, mut id, mut mask) = (0, [0; 8], 0);
            if get(&mut dev, i) == 0
                && luid(id.as_mut_ptr(), &mut mask, dev) == 0
                && let Some(g) = adapters
                    .iter_mut()
                    .find(|g| g.local() && g.id() == u64::from_le_bytes(id))
            {
                g.cuda = Some(i);
                g.optical_flow_api = flow;
            }
        }
    }
    Some(())
}
