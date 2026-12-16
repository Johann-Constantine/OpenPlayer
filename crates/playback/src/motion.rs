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
}

#[derive(Clone, Copy, Debug, Deserialize, Default, Eq, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum Protection {
    #[default]
    Automatic,
    Warn,
    Manual,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub struct Processing {
    pub engine: Engine,
    pub protection: Protection,
    pub confirmed: bool,
    pub quality: bool,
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
            quality: false,
            threshold: 10,
            maximum: 120,
            multiple: 2,
            custom: 60000,
        }
    }
}
impl Processing {
    pub fn validate(self) -> Result<(), String> {
        if self.multiple > 6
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
    pub(crate) fn target(self, source: f64, refresh: Option<f64>) -> Result<Rate, &'static str> {
        let input = Rate::source(source)
            .ok_or("Use a steady 23.976, 24, 25, 29.97, 30, 48, 50, 59.94 or 60 fps clip.")?;
        let hz = refresh
            .filter(|v| v.is_finite() && (20.0..=1000.).contains(v))
            .ok_or("Waiting for the active display refresh rate.")?;
        let output = match self.multiple {
            0 => Rate::target((hz * 1000.).round() as u32),
            1 => Rate::target(self.custom),
            m => Rate(input.0 * u32::from(m), input.1),
        };
        if output.hz() <= input.hz() + 0.001 || output.hz() > 6. * input.hz() + 0.001 {
            return Err("Choose a target above the source rate and at most 6×.");
        }
        if output.hz() > hz + 0.1 || output.hz() > f64::from(self.maximum) + 0.001 {
            return Err("Target exceeds the display refresh rate or your maximum FPS.");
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

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn schedule() {
        let mut c = Processing::default();
        for m in 2..=6 {
            c.maximum = 360;
            c.multiple = m;
            assert_eq!(
                c.target(23.976, Some(165.)),
                Ok(Rate(24000 * m as u32, 1001))
            );
            assert_eq!(c.target(30., Some(240.)), Ok(Rate(30 * m as u32, 1)));
        }
        c.multiple = 1;
        c.custom = 59940;
        assert_eq!(c.target(24., Some(60.)), Ok(Rate(60000, 1001)));
        c.multiple = 0;
        assert_eq!(c.target(25., Some(59.94)), Ok(Rate(60000, 1001)));
        assert!(c.target(24., Some(165.)).is_err());
        c.multiple = 2;
        c.maximum = 100;
        assert!(c.target(60., Some(144.)).is_err());
        assert!(c.target(29.97, Some(50.)).is_err());
        for f in [0., 24.05, 29.9, f64::NAN] {
            assert!(c.target(f, Some(120.)).is_err());
        }
        c.multiple = 7;
        assert!(c.validate().is_err());
    }
}
