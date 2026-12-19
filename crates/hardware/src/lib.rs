//! Platform-neutral, evidence-based playback policy. No platform handles cross IPC.
mod color;
mod gpu;
mod policy;
mod topology;
pub use policy::*;
use serde::Serialize;
pub use topology::*;

#[cfg(windows)]
pub mod windows;

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DecodeSupport {
    pub profile: &'static str,
    pub format: &'static str,
    /// Positive driver configuration counts, not maximum sizes or playback tests.
    pub sizes: Vec<[u32; 2]>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GraphicsAdapter {
    pub name: String,
    pub vendor: Option<&'static str>,
    pub vendor_id: u32,
    pub device_id: u32,
    pub dedicated_mib: usize,
    pub shared_mib: usize,
    pub driver: Option<String>,
    pub software: bool,
    pub integrated: Option<bool>,
    pub detachable: Option<bool>,
    pub remote: bool,
    pub d3d12: Option<bool>,
    pub vulkan: Option<String>,
    pub cuda: Option<i32>,
    pub optical_flow_api: bool,
    pub feature_level: Option<String>,
    pub decode: Option<Vec<DecodeSupport>>,
    pub luid: (i32, u32),
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Hardware {
    pub cpu: String,
    pub manufacturer: Option<String>,
    pub architecture: &'static str,
    pub instructions: Vec<&'static str>,
    pub logical_cores: usize,
    pub physical_cores: Option<usize>,
    pub graphics: Vec<GraphicsAdapter>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Display {
    /// Only populated when a sufficiently specific local identity is available.
    pub key: Option<String>,
    pub name: String,
    pub manufacturer: Option<String>,
    pub adapter: Option<String>,
    pub adapter_index: Option<usize>,
    pub width: u32,
    pub height: u32,
    pub preferred: Option<[u32; 2]>,
    pub refresh: Option<[u32; 2]>,
    pub refresh_hz: Option<f64>,
    pub dpi: Option<u32>,
    pub rotation: Option<u32>,
    pub connector: Option<&'static str>,
    pub external: Option<bool>,
    pub mirrored: bool,
    pub color_mode: &'static str,
    pub color_query: &'static str,
    pub hdr_user: Option<bool>,
    pub dxgi_pq: Option<bool>,
    pub advanced_color: Option<bool>,
    pub color_limited: Option<bool>,
    pub hdr_supported: Option<bool>,
    pub hdr_active: Option<bool>,
    pub wide_gamut: Option<bool>,
    pub color_space: Option<&'static str>,
    pub bits: Option<u32>,
    pub white_nits: Option<u32>,
    pub peak_nits: Option<u32>,
    pub min_nits: Option<f32>,
    pub primaries: Option<[[f32; 2]; 3]>,
    #[serde(skip)]
    pub bounds: Rect,
    #[serde(skip)]
    pub monitor: isize,
}

#[cfg(test)]
mod tests;
