//! Fixed provider registry. IPC selects typed options, never paths, shader
//! source, mpv commands or arbitrary properties.
use super::{Error, Player};
pub use crate::smart::Smart;
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    ffi::CStr,
    fs,
    hash::{BuildHasher, RandomState},
    io::Write,
    path::PathBuf,
};

macro_rules! choices {
    ($name:ident, $($item:ident),+) => {
        #[derive(Clone,Copy,Debug,Default,Deserialize,Serialize,PartialEq,Eq)]
        #[serde(rename_all="camelCase")]
        pub enum $name { #[default] Off, $($item),+ }
    }
}
// One negotiated pre-VO surface feeds independent gpu-next hooks.
choices!(Provider, Standard, Nvidia, Intel, Hdr, Motion, NvidiaHdr);
impl Provider {
    pub fn hdr(self) -> bool {
        matches!(self, Self::Hdr | Self::NvidiaHdr)
    }
}
choices!(Scale, Bicubic, Spline36, Lanczos, Sharp);
choices!(Chroma, Bicubic, Spline36, Krig);
choices!(Upscale, Small, FastA, FastB, FastC, Fsrcnn);
choices!(Dither, Fruit, Ordered);

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields, rename_all = "camelCase", default)]
pub struct Effects {
    pub provider: Provider,
    pub smart: Option<Smart>,
    pub scale: Scale,
    pub chroma: Chroma,
    pub upscale: Upscale,
    pub restore: bool,
    pub denoise: bool,
    pub deband: u8,
    pub grain: u8,
    pub sharpen: u8,
    pub antiring: u8,
    pub dither: Dither,
}

pub struct Shader {
    name: &'static str,
    source: &'static str,
    pub marker: &'static str,
}
macro_rules! shader {
    ($name:literal, $marker:literal) => {
        Shader {
            name: concat!($name, ".glsl"),
            source: include_str!(concat!("../shaders/", $name, ".glsl")),
            marker: $marker,
        }
    };
}
/// WineD3D faulted during compilation of the OUTPUT hook. Never attempt
/// this provider there, including through a restored or malformed request.
pub fn adaptive_supported() -> bool {
    #[cfg(windows)]
    {
        static SUPPORTED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        *SUPPORTED.get_or_init(|| {
            libloading::os::windows::Library::open_already_loaded("ntdll.dll").is_ok_and(|lib| {
                // SAFETY: only check for an export on the already loaded module.
                // No pointer is called or retained after the handle is released.
                unsafe { lib.get::<*const ()>(b"wine_get_version\0").is_err() }
            })
        })
    }
    #[cfg(not(windows))]
    {
        true
    }
}
impl Effects {
    pub const ORIGINAL: Self = Self {
        provider: Provider::Off,
        smart: None,
        scale: Scale::Off,
        chroma: Chroma::Off,
        upscale: Upscale::Off,
        restore: false,
        denoise: false,
        deband: 0,
        grain: 0,
        sharpen: 0,
        antiring: 0,
        dither: Dither::Off,
    };
    pub fn validate(self) -> Result<(), &'static str> {
        if matches!(
            self.provider,
            Provider::Standard | Provider::Nvidia | Provider::Intel
        ) && self.upscale != Upscale::Off
        {
            return Err("D3D11 scaling replaces the shader upscaler. Choose one expansion stage.");
        }
        if self.provider.hdr()
            && (Self {
                provider: Provider::Off,
                ..self
            }) != Self::ORIGINAL
        {
            return Err("RTX HDR outputs PQ. The creative hooks require SDR.");
        }
        if self.smart.is_some_and(|s| !s.valid() || self.sharpen != 0) {
            return Err("Use valid Smart Enhance levels and turn off the second sharpener.");
        }
        if self.deband > 96
            || self.grain > 64
            || self.sharpen > 100
            || self.antiring > 100
            || (self.grain != 0 && self.deband == 0)
        {
            return Err("Invalid intensity or grain without debanding");
        }
        if self.upscale == Upscale::Fsrcnn && self.chroma == Chroma::Krig {
            return Err(
                "KrigBilateral needs the original luma dimensions. Choose native chroma for FSRCNNX.",
            );
        }
        if self.restore && self.fast() {
            return Err("Fast modes already define their restoration stage");
        }
        if self.denoise && self.upscale == Upscale::FastC {
            return Err("Fast C already denoises during scaling");
        }
        Ok(())
    }
    pub fn fast(self) -> bool {
        matches!(
            self.upscale,
            Upscale::FastA | Upscale::FastB | Upscale::FastC
        )
    }
    pub fn scaler(self, base: &'static str) -> &'static str {
        match self.scale {
            Scale::Off => base,
            Scale::Bicubic => "bicubic",
            Scale::Spline36 => "spline36",
            Scale::Lanczos => "ewa_lanczos",
            Scale::Sharp => "ewa_lanczossharp",
        }
    }
    pub fn shaders(self) -> Vec<Shader> {
        let mut out = Vec::new();
        if self.chroma == Chroma::Krig {
            out.push(shader!("KrigBilateral", "KrigBilateral"))
        }
        if self.upscale == Upscale::Fsrcnn {
            out.push(shader!("FSRCNNX_x2_8-0-4-1", "feature map"))
        }
        if self.denoise {
            out.push(shader!(
                "Anime4K_Denoise_Bilateral_Mean",
                "Denoise-Bilateral"
            ))
        }
        if self.smart.is_some() {
            out.push(shader!(
                "OpenPlayer_Smart_Enhance",
                "OpenPlayer Smart Enhance"
            ))
        }
        if self.fast() || self.restore {
            out.push(shader!("Anime4K_Clamp_Highlights", "Clamp"))
        }
        if self.upscale == Upscale::FastA {
            out.push(shader!("Anime4K_Restore_CNN_M", "Restore-CNN"))
        }
        if self.upscale == Upscale::FastB || self.restore {
            out.push(shader!("Anime4K_Restore_CNN_Soft_M", "Restore-CNN"))
        }
        if self.fast() {
            out.push(if self.upscale == Upscale::FastC {
                shader!("Anime4K_Upscale_Denoise_CNN_x2_M", "Upscale")
            } else {
                shader!("Anime4K_Upscale_CNN_x2_M", "Upscale")
            });
            out.push(shader!("Anime4K_AutoDownscalePre_x2", "AutoDownscale"));
            out.push(shader!("Anime4K_AutoDownscalePre_x4", "AutoDownscale"));
        }
        if self.fast() || self.upscale == Upscale::Small {
            out.push(shader!("Anime4K_Upscale_CNN_x2_S", "Upscale"))
        }
        if self.sharpen > 0 {
            out.push(shader!("adaptive-sharpen", "adaptive-sharpen"))
        }
        out
    }
    pub fn order(self, base: &'static str) -> Vec<String> {
        let mut rows = vec![];
        if self.deband > 0 {
            rows.push(format!("Deband {} · grain {}", self.deband, self.grain))
        }
        if self.chroma != Chroma::Off && self.chroma != Chroma::Krig {
            rows.push(format!("{:?} chroma", self.chroma))
        }
        for s in self.shaders() {
            if s.marker != "adaptive-sharpen" {
                rows.push(s.name.trim_end_matches(".glsl").replace('_', " "))
            }
        }
        rows.push(self.scaler(base).to_owned());
        rows.push("Display mapping".into());
        if self.sharpen > 0 {
            rows.push(format!("Adaptive sharpen {}%", self.sharpen))
        }
        if self.dither != Dither::Off {
            rows.push(format!("{:?} dither", self.dither))
        }
        rows
    }
}

#[derive(Default)]
pub(super) struct Managed {
    dir: Option<PathBuf>,
    pub(super) defaults: BTreeMap<&'static CStr, String>,
    pub failed: bool,
    pub capture_failed: bool,
}
impl Drop for Managed {
    fn drop(&mut self) {
        if let Some(path) = &self.dir {
            let _ = fs::remove_dir_all(path);
        }
    }
}
impl Managed {
    pub fn directory(&mut self) -> Result<PathBuf, Error> {
        if let Some(path) = &self.dir {
            return Ok(path.clone());
        }
        let dir = std::env::temp_dir().join(format!(
            "OpenPlayer-{:016x}",
            RandomState::new().hash_one(std::process::id())
        ));
        fs::create_dir(&dir)?;
        self.dir = Some(dir.clone());
        Ok(dir)
    }
    fn paths(&mut self, e: Effects) -> Result<String, Error> {
        let mut paths = vec![];
        let sep = if cfg!(windows) { ";" } else { ":" };
        for asset in e.shaders() {
            let mut path = self.directory()?.join(asset.name);
            let bytes = if asset.marker == "adaptive-sharpen" {
                path.set_file_name(format!("sharpen-{}.glsl", e.sharpen));
                asset.source.replace(
                    "#define curve_height    1.0",
                    &format!("#define curve_height    {:.2}", e.sharpen as f32 / 100.),
                )
            } else {
                asset.source.to_owned()
            };
            let name = path
                .to_str()
                .filter(|p| !p.contains(sep))
                .ok_or(Error::InvalidPath)?;
            if !path.exists() {
                fs::File::create_new(&path)?.write_all(bytes.as_bytes())?;
            }
            if fs::read(&path)? != bytes.as_bytes() {
                return Err(Error::InvalidValue);
            }
            paths.push(name.to_owned());
        }
        Ok(paths.join(sep))
    }
}

impl Player {
    pub(super) fn apply_effects(&mut self, e: Effects) -> Result<(), Error> {
        if e.sharpen > 0 && !adaptive_supported() {
            return Err(Error::InvalidValue);
        }
        e.validate().map_err(|_| Error::InvalidValue)?;
        let mut options = BTreeMap::<&'static CStr, String>::new();
        let shaders = self.managed.paths(e)?;
        if !shaders.is_empty() {
            options.insert(c"glsl-shaders", shaders);
        }
        if let Some(smart) = e.smart {
            options.insert(c"glsl-shader-opts", smart.options());
        }
        if e.deband > 0 {
            options.insert(c"deband", "yes".into());
            options.insert(c"deband-threshold", e.deband.to_string());
            options.insert(c"deband-grain", e.grain.to_string());
        }
        if e.antiring > 0 {
            options.insert(
                c"scale-antiring",
                format!("{:.2}", e.antiring as f32 / 100.),
            );
        }
        if matches!(e.chroma, Chroma::Bicubic | Chroma::Spline36) {
            options.insert(
                c"cscale",
                if e.chroma == Chroma::Bicubic {
                    "bicubic"
                } else {
                    "spline36"
                }
                .into(),
            );
        }
        if e.dither != Dither::Off {
            options.insert(
                c"dither",
                if e.dither == Dither::Fruit {
                    "fruit"
                } else {
                    "ordered"
                }
                .into(),
            );
        }
        // Capture actual runtime defaults before the first change. Avoid even
        // querying optional properties during an Original-only session.
        for &key in options.keys() {
            if !self.managed.defaults.contains_key(key) {
                let value = self.string(key).ok_or_else(|| option_error(key))?;
                self.managed.defaults.insert(key, value);
            }
        }
        for (&key, default) in &self.managed.defaults {
            let value = options.get(key).unwrap_or(default);
            let matches = || {
                self.string(key).is_some_and(|s| {
                    s == *value
                        || s.parse::<f32>()
                            .ok()
                            .zip(value.parse::<f32>().ok())
                            .is_some_and(|(a, b)| (a - b).abs() < 0.00001)
                })
            };
            if !matches() {
                self.set(key, value)?;
                if !matches() {
                    return Err(option_error(key));
                }
            }
        }
        if e == Effects::ORIGINAL {
            self.managed.defaults.clear();
        }
        Ok(())
    }
}
fn option_error(key: &CStr) -> Error {
    Error::Mpv {
        action: format!("verify {}", key.to_string_lossy()),
        message: "optional renderer setting unavailable".into(),
    }
}
