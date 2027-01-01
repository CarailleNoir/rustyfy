use serde::{Deserialize, Serialize};

use crate::form::is_usual;
use crate::{Ink, Inks, Measure, Tone};

pub const MOST_LIGHTS: usize = 8;
pub const MOST_SHAPES: usize = 16;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "kebab-case")]
pub struct Backdrop {
    pub source: Source,
    pub fill: Inks,
    #[serde(skip_serializing_if = "is_usual")]
    pub gradient: Spread,
    pub angle: Measure<0, 360>,
    #[serde(
        skip_serializing_if = "Vec::is_empty",
        deserialize_with = "few::<_, _, MOST_LIGHTS>"
    )]
    pub lights: Vec<Light>,
    #[serde(
        skip_serializing_if = "Vec::is_empty",
        deserialize_with = "few::<_, _, MOST_SHAPES>"
    )]
    pub shapes: Vec<Figure>,
    #[serde(skip_serializing_if = "is_usual")]
    pub pattern: Pattern,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pattern_fill: Option<Ink>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pattern_size: Option<Measure<6, 160>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pattern_width: Option<Measure<1, 24>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pattern_angle: Option<Measure<0, 360>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub vignette: Option<Measure<0, 100>>,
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

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Spread {
    #[default]
    Linear,
    Radial,
    Conic,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Pattern {
    #[default]
    None,
    Dots,
    Grid,
    Lines,
    Waves,
    Zigzag,
    Checker,
    Crosses,
    Rings,
    Hexagons,
    Triangles,
    Bricks,
    Stars,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Outline {
    Circle,
    Ring,
    Square,
    Frame,
    Triangle,
    Hexagon,
    Star,
    Heart,
    Line,
    Moon,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
pub struct Light {
    pub color: Ink,
    pub x: Measure<0, 100>,
    pub y: Measure<0, 100>,
    pub size: Measure<5, 150>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
pub struct Figure {
    pub shape: Outline,
    pub color: Ink,
    pub x: Measure<0, 100>,
    pub y: Measure<0, 100>,
    pub size: Measure<1, 150>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub angle: Option<Measure<0, 360>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width: Option<Measure<1, 80>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blur: Option<Measure<0, 100>>,
}

impl Default for Backdrop {
    fn default() -> Self {
        Self {
            source: Source::Colors,
            fill: Inks::one(Tone::Window, 100),
            gradient: Spread::Linear,
            angle: Measure::new(180),
            lights: Vec::new(),
            shapes: Vec::new(),
            pattern: Pattern::None,
            pattern_fill: None,
            pattern_size: None,
            pattern_width: None,
            pattern_angle: None,
            vignette: None,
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

fn few<'de, D, T, const MOST: usize>(deserializer: D) -> Result<Vec<T>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Deserialize<'de>,
{
    let entries = Vec::<T>::deserialize(deserializer)?;
    if entries.len() > MOST {
        return Err(serde::de::Error::custom(format!("{MOST} au maximum")));
    }
    Ok(entries)
}
