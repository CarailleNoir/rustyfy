use std::fmt;

use serde::de::Error;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Color(pub u32);

const GREY: f32 = 0.15;

impl Color {
    pub fn parse(text: &str) -> Option<Self> {
        let digits = text.strip_prefix('#').unwrap_or(text);
        let valid = digits.len() == 6 && digits.bytes().all(|byte| byte.is_ascii_hexdigit());
        valid
            .then(|| u32::from_str_radix(digits, 16).ok())
            .flatten()
            .map(Self)
    }

    pub fn channels(self) -> [u8; 3] {
        let [_, red, green, blue] = self.0.to_be_bytes();
        [red, green, blue]
    }

    #[must_use]
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    pub fn over(self, under: Self, share: f32) -> Self {
        let mut mixed = under.channels();
        for (channel, own) in mixed.iter_mut().zip(self.channels()) {
            let level = f32::from(*channel).mul_add(1.0 - share, f32::from(own) * share);
            *channel = level.round() as u8;
        }
        Self::from(mixed)
    }

    #[must_use]
    pub fn lighter(self, percent: u16) -> Self {
        Self(0xff_ff_ff).over(self, share(percent))
    }

    #[must_use]
    pub fn darker(self, percent: u16) -> Self {
        Self(0).over(self, share(percent))
    }

    #[must_use]
    pub fn vivid(self, percent: u16) -> Self {
        self.turned(0.0, |level| level + (1.0 - level) * share(percent))
    }

    #[must_use]
    pub fn soft(self, percent: u16) -> Self {
        self.turned(0.0, |level| level * (1.0 - share(percent)))
    }

    #[must_use]
    pub fn spin(self, degrees: u16) -> Self {
        self.turned(f32::from(degrees), |level| level)
    }

    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    pub fn hue(self) -> Option<u16> {
        let (hue, saturation, _) =
            parted(self.channels().map(|channel| f32::from(channel) / 255.0));
        (saturation >= GREY).then(|| (hue * 60.0).rem_euclid(360.0) as u16)
    }

    #[must_use]
    pub fn readable(self) -> Self {
        let (black, white) = (Self(0), Self(0xff_ff_ff));
        if self.contrast(black) >= self.contrast(white) {
            black
        } else {
            white
        }
    }

    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    fn turned(self, degrees: f32, intensity: impl Fn(f32) -> f32) -> Self {
        let levels = self.channels().map(|channel| f32::from(channel) / 255.0);
        let (hue, saturation, lightness) = parted(levels);
        let hue = (hue + degrees / 60.0).rem_euclid(6.0);
        let saturation = if saturation > 0.0 {
            intensity(saturation)
        } else {
            0.0
        };
        let chroma = (1.0 - (2.0 * lightness - 1.0).abs()) * saturation;
        let middle = chroma * (1.0 - (hue % 2.0 - 1.0).abs());
        let mixed = match hue {
            hue if hue < 1.0 => [chroma, middle, 0.0],
            hue if hue < 2.0 => [middle, chroma, 0.0],
            hue if hue < 3.0 => [0.0, chroma, middle],
            hue if hue < 4.0 => [0.0, middle, chroma],
            hue if hue < 5.0 => [middle, 0.0, chroma],
            _ => [chroma, 0.0, middle],
        };
        let base = lightness - chroma / 2.0;
        Self::from(mixed.map(|level| ((level + base).clamp(0.0, 1.0) * 255.0).round() as u8))
    }

    pub fn luminance(self) -> f32 {
        let [red, green, blue] = self.channels().map(|channel| {
            let level = f32::from(channel) / 255.0;
            if level <= 0.040_45 {
                level / 12.92
            } else {
                ((level + 0.055) / 1.055).powf(2.4)
            }
        });
        0.2126 * red + 0.7152 * green + 0.0722 * blue
    }

    pub fn contrast(self, other: Self) -> f32 {
        let (one, two) = (self.luminance(), other.luminance());
        (one.max(two) + 0.05) / (one.min(two) + 0.05)
    }
}

fn share(percent: u16) -> f32 {
    f32::from(percent.min(100)) / 100.0
}

fn parted([red, green, blue]: [f32; 3]) -> (f32, f32, f32) {
    let (most, least) = (red.max(green).max(blue), red.min(green).min(blue));
    let (spread, lightness) = (most - least, f32::midpoint(most, least));
    if spread <= 0.0 {
        return (0.0, 0.0, lightness);
    }
    let hue = if most <= red {
        (green - blue) / spread
    } else if most <= green {
        (blue - red) / spread + 2.0
    } else {
        (red - green) / spread + 4.0
    };
    let saturation = spread / (1.0 - (2.0 * lightness - 1.0).abs());
    (hue, saturation.min(1.0), lightness)
}

impl From<[u8; 3]> for Color {
    fn from([red, green, blue]: [u8; 3]) -> Self {
        Self(u32::from_be_bytes([0, red, green, blue]))
    }
}

impl fmt::Display for Color {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "#{:06x}", self.0)
    }
}

impl Serialize for Color {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for Color {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        Self::parse(&text).ok_or_else(|| D::Error::custom("une couleur s’écrit #rrvvbb"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colors_are_written_the_way_they_are_read() {
        assert_eq!(Color::parse("#1ED760"), Some(Color(0x1e_d7_60)));
        assert_eq!(Color(0x00_00_0a).to_string(), "#00000a");
        assert_eq!(Color::from([1, 2, 3]).channels(), [1, 2, 3]);
        assert_eq!(Color::parse("#12345"), None);
        assert_eq!(Color::parse("#+12345"), None);
    }

    #[test]
    fn colors_can_be_derived_from_another() {
        let red = Color(0xff_00_00);
        assert_eq!(red.spin(120), Color(0x00_ff_00));
        assert_eq!(red.spin(360), red);
        assert_eq!(red.soft(100), Color(0x80_80_80));
        assert_eq!(red.lighter(50), Color(0xff_80_80));
        assert_eq!(red.darker(100), Color(0));
        assert_eq!(Color(0x99_66_66).vivid(100), Color(0xff_00_00));
        assert_eq!(Color(0x80_80_80).vivid(80), Color(0x80_80_80));
        assert_eq!(Color(0x1e_d7_60).readable(), Color(0));
        assert_eq!(Color(0x2b_10_55).readable(), Color(0xff_ff_ff));
    }

    #[test]
    fn black_and_white_have_the_strongest_contrast() {
        assert!((Color(0).contrast(Color(0xff_ff_ff)) - 21.0).abs() < 0.01);
    }
}
