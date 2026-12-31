use serde::{Deserialize, Serialize};

use crate::{Ink, Inks, Measure, Tone};

pub const MOST_LIGHTS: usize = 8;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "kebab-case")]
pub struct Backdrop {
    pub source: Source,
    pub fill: Inks,
    pub angle: Measure<0, 360>,
    #[serde(skip_serializing_if = "Vec::is_empty", deserialize_with = "few")]
    pub lights: Vec<Light>,
    pub blur: Measure<0, 100>,
    pub saturation: Measure<0, 250>,
    pub dim: Measure<0, 100>,
    pub grain: Measure<0, 100>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Source {
    #[default]
    Colors,
    Cover,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
pub struct Light {
    pub color: Ink,
    pub x: Measure<0, 100>,
    pub y: Measure<0, 100>,
    pub size: Measure<5, 150>,
}

impl Default for Backdrop {
    fn default() -> Self {
        Self {
            source: Source::Colors,
            fill: Inks::one(Tone::Window, 100),
            angle: Measure::new(180),
            lights: Vec::new(),
            blur: Measure::new(60),
            saturation: Measure::new(100),
            dim: Measure::new(0),
            grain: Measure::new(0),
        }
    }
}

impl Backdrop {
    pub fn is_empty(&self) -> bool {
        self == &Self::default()
    }
}

fn few<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<Vec<Light>, D::Error> {
    let lights = Vec::<Light>::deserialize(deserializer)?;
    if lights.len() > MOST_LIGHTS {
        return Err(serde::de::Error::custom(format!(
            "{MOST_LIGHTS} lumières au maximum"
        )));
    }
    Ok(lights)
}
