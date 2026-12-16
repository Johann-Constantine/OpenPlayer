//! Settings for OpenPlayer's independent, single-pass SDR enhancer.
//! Only bounded integers can reach mpv's uniform key/value list.
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Smart {
    pub intensity: u8,
    pub detail: u8,
    pub threshold: u8,
    pub radius: u8,
    pub texture: u8,
    pub edges: u8,
    pub dark: u8,
    pub saturation: u8,
    pub contrast: u8,
    pub luminance: i8,
    pub shadows: u8,
    pub highlights: u8,
}

impl Default for Smart {
    fn default() -> Self {
        Self {
            intensity: 78,
            detail: 38,
            threshold: 18,
            radius: 45,
            texture: 55,
            edges: 74,
            dark: 40,
            saturation: 32,
            contrast: 42,
            luminance: -4,
            shadows: 75,
            highlights: 85,
        }
    }
}

impl Smart {
    fn values(self) -> [(&'static str, i16); 12] {
        [
            ("intensity", self.intensity.into()),
            ("detail", self.detail.into()),
            ("threshold", self.threshold.into()),
            ("radius", self.radius.into()),
            ("texture", self.texture.into()),
            ("edges", self.edges.into()),
            ("dark", self.dark.into()),
            ("saturation", self.saturation.into()),
            ("contrast", self.contrast.into()),
            ("luminance", self.luminance.into()),
            ("shadows", self.shadows.into()),
            ("highlights", self.highlights.into()),
        ]
    }
    pub(super) fn valid(self) -> bool {
        self.intensity > 0
            && self.values().iter().all(|(k, n)| {
                if *k == "luminance" {
                    (-50..=50).contains(n)
                } else {
                    (0..=100).contains(n)
                }
            })
    }
    pub(super) fn options(self) -> String {
        self.values()
            .map(|(key, value)| format!("ops_{key}={value}"))
            .join(",")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::effects::{Effects, Provider};

    #[test]
    fn uniforms_are_bounded_and_defaults_match_the_hook() {
        let smart = Smart::default();
        let source = include_str!("../shaders/OpenPlayer_Smart_Enhance.glsl");
        for (name, value) in smart.values() {
            let param = source
                .split(&format!("//!PARAM ops_{name}\n"))
                .nth(1)
                .unwrap();
            assert_eq!(
                param.lines().nth(3).unwrap().parse::<f32>().unwrap(),
                value as f32
            );
        }
        assert!(smart.valid());
        for bad in [
            Smart {
                intensity: 0,
                ..smart
            },
            Smart {
                edges: 101,
                ..smart
            },
            Smart {
                luminance: -51,
                ..smart
            },
            Smart {
                threshold: 255,
                ..smart
            },
        ] {
            assert!(!bad.valid());
        }
        let on = Effects {
            smart: Some(smart),
            ..Effects::ORIGINAL
        };
        assert!(on.validate().is_ok());
        assert_eq!(on.shaders().len(), 1);
        assert!(
            Effects {
                provider: Provider::Motion,
                ..on
            }
            .validate()
            .is_err()
        );
        assert!(Effects { sharpen: 20, ..on }.validate().is_err());
    }
}
