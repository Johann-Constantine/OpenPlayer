//! User settings remain separate from the negotiated per-stream filter.
use serde::Deserialize;

#[derive(Clone, Copy, Debug, Deserialize, Default, Eq, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum Engine {
    #[default]
    Auto,
    Ffmpeg,
    Amf,
    Rife,
    Mvtools,
    Nvof,
}

#[derive(Clone, Copy, Debug, Deserialize, Default, Eq, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum Protection {
    #[default]
    Automatic,
    Warn,
    Manual,
}

#[derive(Clone, Copy, Debug, Deserialize, Default, Eq, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Spatial {
    #[default]
    Preserve,
    Balanced,
    Smooth,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub struct Processing {
    pub engine: Engine,
    pub protection: Protection,
    pub confirmed: bool,
    pub managed: bool,
    pub quality: bool,
    pub spatial: Spatial,
    /// Explicit frame cap. Zero uses the spatial policy.
    pub height: u16,
    pub auto_rate: bool,
    /// 0 selects the plugin default, 1..16 request Vulkan ordinal 0..15.
    pub device: u8,
    pub cuda_device: u8,
    pub display_motion: bool,
    pub motion_scale: u8,
    pub trust: i8,
    pub steps: u8,
    pub threshold: u8,
    pub maximum: u16,
    /// 0 matches display, 1 uses custom milli-Hz, otherwise integer multiplier.
    pub multiple: u8,
    pub custom: u32,
}
impl Default for Processing {
    fn default() -> Self {
        Self {
            engine: Engine::Auto,
            protection: Protection::Automatic,
            confirmed: false,
            managed: false,
            quality: false,
            height: 0,
            spatial: Spatial::Preserve,
            auto_rate: false,
            device: 0,
            cuda_device: 0,
            display_motion: false,
            motion_scale: 50,
            trust: 0,
            steps: 3,
            threshold: 10,
            maximum: 120,
            multiple: 2,
            custom: 60000,
        }
    }
}
impl Processing {
    pub(crate) fn dimensions(self, source: [i64; 2], smaller: bool) -> [i64; 2] {
        match (self.height, self.spatial) {
            (0, Spatial::Smooth) => working_size(source, 720, smaller),
            (0, _) => source,
            (cap, _) => working_size(source, cap, false),
        }
    }

    pub fn validate(self) -> Result<(), String> {
        if !matches!(self.height, 0 | 180 | 270 | 360 | 540 | 720 | 1080)
            || self.device > 16
            || self.cuda_device > 15
            || !(50..=100).contains(&self.motion_scale)
            || !(-95..=100).contains(&self.trust)
            || self.steps > 16
            || self.multiple > 6
            || !(24000..=360000).contains(&self.custom)
            || !(24..=360).contains(&self.maximum)
            || !(1..=50).contains(&self.threshold)
        {
            return Err("Invalid frame generation settings".into());
        }
        Ok(())
    }
    pub(crate) fn permits(self) -> bool {
        self.confirmed || self.protection == Protection::Manual
    }
    pub(crate) fn target(
        self,
        source: f64,
        refresh: Option<f64>,
        speed: f64,
    ) -> Result<Rate, &'static str> {
        if !speed.is_finite() || !(0.25..=4.).contains(&speed) {
            return Err("Waiting for a stable playback speed.");
        }
        let input = Rate::source(source)
            .ok_or("Use a steady 23.976, 24, 25, 29.97, 30, 48, 50, 59.94 or 60 fps clip.")?;
        let hz = refresh
            .filter(|v| v.is_finite() && (20.0..=1000.).contains(v))
            .ok_or("Waiting for the active display refresh rate.")?;
        let limit = (hz / speed).min(self.maximum as f64).min(input.hz() * 6.);
        let mut output = match self.multiple {
            0 => Rate::target((hz / speed * 1000.).round() as u32),
            1 => Rate::target(self.custom),
            m => Rate(input.0 * u32::from(m), input.1),
        };
        if self.auto_rate && output.hz() > limit {
            output = Rate::target((limit * 1000.).floor() as u32);
        }
        if output.hz() < 1. || output.hz() > 360.001 {
            return Err("Choose an output up to 360 fps.");
        }
        if output.hz() <= input.hz() + 0.001 || output.hz() > 6. * input.hz() + 0.001 {
            return Err("Choose a target above the source rate and at most 6×.");
        }
        if output.hz() * speed > hz + 0.1 || output.hz() > f64::from(self.maximum) + 0.001 {
            return Err(
                "Target exceeds the display at this playback speed or your FPS limit. Enable adaptive rate or lower the target.",
            );
        }
        Ok(output)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Rate(pub u32, pub u32);

impl Rate {
    pub fn source(fps: f64) -> Option<Self> {
        [
            Self(24000, 1001),
            Self(24, 1),
            Self(25, 1),
            Self(30000, 1001),
            Self(30, 1),
            Self(48000, 1001),
            Self(48, 1),
            Self(50, 1),
            Self(60000, 1001),
            Self(60, 1),
        ]
        .into_iter()
        .find(|r| (fps - r.hz()).abs() < 0.0025)
    }
    fn target(milli: u32) -> Self {
        let hz = milli as f64 / 1000.;
        [24, 30, 48, 60, 72, 90, 96, 120, 144, 180, 240]
            .map(|n| Self(n * 1000, 1001))
            .into_iter()
            .find(|r| (r.hz() - hz).abs() < 0.00051)
            .unwrap_or(Self(milli, 1000))
    }
    pub fn hz(self) -> f64 {
        self.0 as f64 / self.1 as f64
    }
}

/// Scale before motion. Never enlarge, stretch or create an odd chroma plane.
fn working_size(src: [i64; 2], cap: u16, reduced: bool) -> [i64; 2] {
    let height = f64::from(cap);
    let ratio = (height / src[1] as f64)
        .min(height * 16. / (9. * src[0] as f64))
        .min(1.);
    let ratio = if reduced { ratio * 0.67 } else { ratio };
    src.map(|n| ((n as f64 * ratio / 2.).round() as i64) * 2)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn preserve_pixels_even_under_pressure() {
        for spatial in [Spatial::Preserve, Spatial::Balanced, Spatial::Smooth] {
            let o = Processing {
                spatial,
                ..Default::default()
            };
            let size = [1920, 1080];
            if spatial == Spatial::Smooth {
                assert_eq!(o.dimensions(size, false), [1280, 720]);
            } else {
                assert_eq!(o.dimensions(size, true), size);
            }
        }
    }
    #[test]
    fn speed_budget_and_conversion() {
        let mut c = Processing::default();
        for (src, hz) in [
            (23.976, 48000. / 1001.),
            (24., 48.),
            (25., 50.),
            (30., 60.),
            (60., 120.),
        ] {
            assert!((c.target(src, Some(120.), 1.).unwrap().hz() - hz).abs() < 1e-5);
        }
        assert!(c.target(24., Some(60.), 1.5).is_err());
        c.auto_rate = true;
        assert_eq!(c.target(24., Some(60.), 1.5).unwrap().hz(), 40.);
        c.multiple = 1;
        c.custom = 60000;
        assert_eq!(c.target(24., Some(60.), 1.).unwrap().hz(), 60.);

        assert_eq!(working_size([1920, 1080], 360, false), [640, 360]);
        assert_eq!(working_size([320, 180], 720, false), [320, 180]);
        assert!(working_size([1920, 1080], 360, true)[1] < 360);
    }
    #[test]
    fn schedule() {
        let mut c = Processing::default();
        for m in 2..=6 {
            c.maximum = 360;
            c.multiple = m;
            assert_eq!(
                c.target(23.976, Some(165.), 1.),
                Ok(Rate(24000 * m as u32, 1001))
            );
            assert_eq!(c.target(30., Some(240.), 1.), Ok(Rate(30 * m as u32, 1)));
        }
        c.multiple = 1;
        c.custom = 59940;
        assert_eq!(c.target(24., Some(60.), 1.), Ok(Rate(60000, 1001)));
        c.multiple = 0;
        assert_eq!(c.target(25., Some(59.94), 1.), Ok(Rate(60000, 1001)));
        assert!(c.target(24., Some(165.), 1.).is_err());
        c.multiple = 2;
        c.maximum = 100;
        assert!(c.target(60., Some(144.), 1.).is_err());
        assert!(c.target(29.97, Some(50.), 1.).is_err());
        for f in [0., 24.05, 29.9, f64::NAN] {
            assert!(c.target(f, Some(120.), 1.).is_err());
        }
        c.multiple = 7;
        assert!(c.validate().is_err());
    }
}
