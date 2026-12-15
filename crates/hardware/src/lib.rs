//! Display capability data and playback policy, independent of the desktop UI.

use serde::Serialize;

#[cfg(windows)]
pub mod windows;

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GraphicsAdapter {
    pub name: String,
    pub software: bool,
    pub integrated: Option<bool>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Hardware {
    pub cpu: String,
    pub logical_cores: usize,
    pub graphics: Vec<GraphicsAdapter>,
}

impl Hardware {
    pub fn has_hardware_adapter(&self) -> bool {
        self.graphics.iter().any(|g| !g.software)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Display {
    pub id: String,
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub refresh_hz: Option<f64>,
    pub connector: Option<&'static str>,
    pub external: Option<bool>,
    pub hdr_supported: Option<bool>,
    pub hdr_active: bool,
    pub wide_gamut: Option<bool>,
    pub peak_nits: Option<u32>,
    pub primaries: Option<[[f32; 2]; 3]>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DisplayConnection {
    pub name: String,
    pub connector: Option<&'static str>,
    pub external: Option<bool>,
}

pub struct Displays {
    pub active: Option<Display>,
    pub connected: Vec<DisplayConnection>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Profile {
    Balanced,
    HighResolution,
    HighRefresh,
    Compatibility,
}

impl Profile {
    pub fn select(display: Option<&Display>, accelerated: bool, automatic: bool) -> Self {
        if !automatic || !accelerated {
            return Self::Compatibility;
        }
        match display {
            Some(display) if display.refresh_hz.is_some_and(|hz| hz >= 100.0) => Self::HighRefresh,
            Some(display)
                if u64::from(display.width) * u64::from(display.height) >= 3840 * 2160 =>
            {
                Self::HighResolution
            }
            _ => Self::Balanced,
        }
    }

    pub fn scaler(self) -> &'static str {
        match self {
            Self::HighResolution => "ewa_lanczossharp",
            Self::Balanced => "spline36",
            Self::HighRefresh => "bicubic",
            Self::Compatibility => "bilinear",
        }
    }

    pub fn hardware_decode(self) -> bool {
        self != Self::Compatibility
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selects_profiles_for_display_modes_and_software_fallback() {
        let mut display = Display {
            id: "display".into(),
            name: "Display".into(),
            width: 3840,
            height: 2160,
            refresh_hz: Some(60.0),
            connector: None,
            external: None,
            hdr_supported: Some(true),
            hdr_active: false,
            wide_gamut: None,
            peak_nits: None,
            primaries: None,
        };
        assert_eq!(
            Profile::select(Some(&display), true, true),
            Profile::HighResolution
        );
        let mut machine = Hardware {
            cpu: "CPU".into(),
            logical_cores: 1,
            graphics: vec![GraphicsAdapter {
                name: "Basic Render Driver".into(),
                software: true,
                integrated: None,
            }],
        };
        assert!(!machine.has_hardware_adapter());
        for integrated in [true, false] {
            machine.graphics.push(GraphicsAdapter {
                name: "GPU".into(),
                software: false,
                integrated: Some(integrated),
            });
        }
        display.width = 2560;
        display.height = 1600;
        display.refresh_hz = Some(165.04);
        assert_eq!(
            Profile::select(Some(&display), machine.has_hardware_adapter(), true),
            Profile::HighRefresh
        );
        assert_eq!(
            Profile::select(Some(&display), true, true),
            Profile::HighRefresh
        );
        assert_eq!(
            Profile::select(Some(&display), false, true),
            Profile::Compatibility
        );
        assert_eq!(
            Profile::select(Some(&display), true, false),
            Profile::Compatibility
        );
    }
}
