use std::fmt;

use crate::{Color, Tone};

pub const MOST_STEPS: usize = 3;
const WHOLE: u16 = 100;
const TURN: u16 = 360;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Blend {
    Lighter(u16),
    Darker(u16),
    Vivid(u16),
    Soft(u16),
    Spin(u16),
    Readable,
    Mix(Tone, u16),
}

pub struct Recipe {
    pub name: &'static str,
    pub shape: &'static str,
    pub about: &'static str,
}

const fn recipe(name: &'static str, shape: &'static str, about: &'static str) -> Recipe {
    Recipe { name, shape, about }
}

pub const RECIPES: [Recipe; 7] = [
    recipe("lighter", "lighter(accent, 20)", "Plus clair de 20 %"),
    recipe("darker", "darker(accent, 20)", "Plus foncé de 20 %"),
    recipe(
        "mix",
        "mix(panel, accent, 30)",
        "La première couleur, mélangée à 30 % de la deuxième",
    ),
    recipe("vivid", "vivid(accent, 40)", "Plus vif de 40 %"),
    recipe("soft", "soft(accent, 40)", "Plus gris de 40 %"),
    recipe(
        "spin",
        "spin(accent, 120)",
        "Tourne la teinte de 120 degrés. 180 donne la couleur opposée",
    ),
    recipe(
        "readable",
        "readable(accent)",
        "Noir ou blanc, celui qui se lit le mieux dessus",
    ),
];

impl Blend {
    pub fn apply(self, color: Color, other: impl Fn(Tone) -> Color) -> Color {
        match self {
            Self::Lighter(percent) => color.lighter(percent),
            Self::Darker(percent) => color.darker(percent),
            Self::Vivid(percent) => color.vivid(percent),
            Self::Soft(percent) => color.soft(percent),
            Self::Spin(degrees) => color.spin(degrees),
            Self::Readable => color.readable(),
            Self::Mix(tone, percent) => {
                other(tone).over(color, f32::from(percent.min(WHOLE)) / 100.0)
            }
        }
    }

    pub fn named(name: &str, other: Option<Tone>, amount: Option<u16>) -> Option<Self> {
        let percent = amount.filter(|amount| *amount <= WHOLE);
        match (name, other) {
            ("lighter", None) => percent.map(Self::Lighter),
            ("darker", None) => percent.map(Self::Darker),
            ("vivid", None) => percent.map(Self::Vivid),
            ("soft", None) => percent.map(Self::Soft),
            ("spin", None) => amount.filter(|amount| *amount <= TURN).map(Self::Spin),
            ("readable", None) if amount.is_none() => Some(Self::Readable),
            ("mix", Some(other)) => percent.map(|percent| Self::Mix(other, percent)),
            _ => None,
        }
    }

    pub const fn name(self) -> &'static str {
        match self {
            Self::Lighter(_) => "lighter",
            Self::Darker(_) => "darker",
            Self::Vivid(_) => "vivid",
            Self::Soft(_) => "soft",
            Self::Spin(_) => "spin",
            Self::Readable => "readable",
            Self::Mix(..) => "mix",
        }
    }
}

impl fmt::Display for Blend {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Lighter(amount)
            | Self::Darker(amount)
            | Self::Vivid(amount)
            | Self::Soft(amount)
            | Self::Spin(amount) => write!(formatter, ", {amount})"),
            Self::Readable => formatter.write_str(")"),
            Self::Mix(tone, amount) => write!(formatter, ", {tone}, {amount})"),
        }
    }
}
