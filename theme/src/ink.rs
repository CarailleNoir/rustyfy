use std::fmt;

use serde::de::{Error, SeqAccess, Visitor};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::blend::{Blend, MOST_STEPS};
use crate::{Color, Colors};

pub const MOST_INKS: usize = 5;
const HOVER: u8 = 10;
const FULL: u8 = 100;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ink {
    pub tone: Tone,
    pub strength: u8,
    steps: [Option<Blend>; MOST_STEPS],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Plain(Color),
    Window,
    Panel,
    Surface,
    Raised,
    Menu,
    Selected,
    Text,
    Subdued,
    Track,
    Accent,
    OnAccent,
    Cover,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Inks(Vec<Ink>);

#[derive(Clone, Copy, Debug)]
pub struct Palette {
    pub colors: Colors<Color>,
    pub cover: Color,
}

impl Tone {
    pub const NAMES: [(&'static str, Self); 12] = [
        ("accent", Self::Accent),
        ("text", Self::Text),
        ("panel", Self::Panel),
        ("window", Self::Window),
        ("subdued", Self::Subdued),
        ("surface", Self::Surface),
        ("raised", Self::Raised),
        ("menu", Self::Menu),
        ("selected", Self::Selected),
        ("track", Self::Track),
        ("on-accent", Self::OnAccent),
        ("cover", Self::Cover),
    ];

    pub fn parse(text: &str) -> Option<Self> {
        if text.starts_with('#') {
            return Color::parse(text).map(Self::Plain);
        }
        Self::NAMES
            .iter()
            .find(|(name, _)| *name == text)
            .map(|(_, tone)| *tone)
    }
}

impl fmt::Display for Tone {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Self::Plain(color) = self {
            return write!(formatter, "{color}");
        }
        let name = Self::NAMES.iter().find(|(_, tone)| tone == self);
        formatter.write_str(name.map_or("", |(name, _)| name))
    }
}

impl Palette {
    pub fn color(&self, tone: Tone) -> Color {
        match tone {
            Tone::Plain(color) => color,
            Tone::Cover => self.cover,
            named => self.colors.of(named).unwrap_or(self.cover),
        }
    }

    pub fn paint(&self, ink: Ink) -> Color {
        ink.mixed(self.color(ink.tone), |tone| self.color(tone))
    }
}

impl Ink {
    pub const fn new(tone: Tone, strength: u8) -> Self {
        Self {
            tone,
            strength,
            steps: [None; MOST_STEPS],
        }
    }

    pub const fn plain(color: u32, strength: u8) -> Self {
        Self::new(Tone::Plain(Color(color)), strength)
    }

    pub fn parse(text: &str) -> Option<Self> {
        let text = text.trim();
        let (shade, strength) = match text.strip_suffix('%') {
            Some(rest) => {
                let (shade, dose) = rest.rsplit_once(char::is_whitespace)?;
                (shade.trim_end(), dose.parse().ok()?)
            }
            None => (text, FULL),
        };
        let mut ink = Self::new(Tone::Cover, strength);
        ink.read(shade, 0)?;
        (strength <= FULL).then_some(ink)
    }

    fn read(&mut self, text: &str, depth: usize) -> Option<usize> {
        let text = text.trim();
        let Some((name, inside)) = text.split_once('(') else {
            self.tone = Tone::parse(text)?;
            return Some(0);
        };
        if depth >= MOST_STEPS {
            return None;
        }
        let mut words = split(inside.strip_suffix(')')?);
        let step = self.read(words.next()?, depth + 1)?;
        let (mut other, mut amount) = (None, None);
        for word in words {
            let word = word.trim();
            if let Ok(number) = word.parse() {
                amount.replace(number).is_none().then_some(())?;
            } else {
                other.replace(Tone::parse(word)?).is_none().then_some(())?;
            }
        }
        *self.steps.get_mut(step)? = Some(Blend::named(name.trim_end(), other, amount)?);
        Some(step + 1)
    }

    pub fn opacity(self) -> f32 {
        f32::from(self.strength) / 100.0
    }

    pub fn mixed(self, base: Color, other: impl Fn(Tone) -> Color) -> Color {
        self.steps
            .into_iter()
            .flatten()
            .fold(base, |color, step| step.apply(color, &other))
    }

    pub fn tones(self) -> impl Iterator<Item = Tone> {
        let others = self.steps.into_iter().flatten().filter_map(|step| {
            if let Blend::Mix(tone, _) = step {
                Some(tone)
            } else {
                None
            }
        });
        std::iter::once(self.tone).chain(others)
    }

    #[must_use]
    pub fn with_strength(self, strength: u8) -> Self {
        let strength = strength.min(FULL);
        Self { strength, ..self }
    }

    fn stronger(self) -> Self {
        self.with_strength(self.strength.saturating_add(HOVER))
    }
}

fn split(text: &str) -> impl Iterator<Item = &str> {
    let mut depth = 0_usize;
    text.split(move |letter| {
        match letter {
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            _ => {}
        }
        letter == ',' && depth == 0
    })
}

impl Inks {
    pub fn one(tone: Tone, strength: u8) -> Self {
        Self(vec![Ink::new(tone, strength)])
    }

    pub fn as_slice(&self) -> &[Ink] {
        &self.0
    }

    pub fn iter(&self) -> impl Iterator<Item = Ink> + '_ {
        self.0.iter().copied()
    }

    #[must_use]
    pub fn stronger(&self) -> Self {
        Self(self.iter().map(Ink::stronger).collect())
    }
}

impl From<Ink> for Inks {
    fn from(ink: Ink) -> Self {
        Self(vec![ink])
    }
}

impl fmt::Display for Ink {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let steps = || self.steps.iter().flatten();
        for step in steps().rev() {
            write!(formatter, "{}(", step.name())?;
        }
        write!(formatter, "{}", self.tone)?;
        for step in steps() {
            write!(formatter, "{step}")?;
        }
        if self.strength < FULL {
            write!(formatter, " {}%", self.strength)?;
        }
        Ok(())
    }
}

impl Serialize for Ink {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for Ink {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        Self::parse(&text).ok_or_else(|| D::Error::custom(refusal(&text)))
    }
}

fn refusal(text: &str) -> String {
    format!(
        "couleur inconnue « {text} », écris #rrvvbb ou un nom comme accent, avec « 40% » derrière si tu veux"
    )
}

impl Serialize for Inks {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self.0.as_slice() {
            [ink] => ink.serialize(serializer),
            inks => inks.serialize(serializer),
        }
    }
}

impl<'de> Deserialize<'de> for Inks {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Reader;

        impl<'de> Visitor<'de> for Reader {
            type Value = Inks;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("une couleur ou une liste de couleurs")
            }

            fn visit_str<E: Error>(self, text: &str) -> Result<Inks, E> {
                Ink::parse(text)
                    .map(|ink| Inks(vec![ink]))
                    .ok_or_else(|| E::custom(refusal(text)))
            }

            fn visit_seq<A: SeqAccess<'de>>(self, mut list: A) -> Result<Inks, A::Error> {
                let mut inks = Vec::new();
                while let Some(ink) = list.next_element()? {
                    inks.push(ink);
                    if inks.len() > MOST_INKS {
                        return Err(A::Error::custom(format!("{MOST_INKS} couleurs au maximum")));
                    }
                }
                if inks.is_empty() {
                    return Err(A::Error::custom("il faut au moins une couleur"));
                }
                Ok(Inks(inks))
            }
        }

        deserializer.deserialize_any(Reader)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Theme;

    #[test]
    fn inks_are_written_the_way_they_are_read() -> Result<(), serde_json::Error> {
        for text in [
            r##""#ff0000""##,
            r#""accent 40%""#,
            r##"["#ffffff 20%","on-accent"]"##,
            r#""lighter(accent, 20) 40%""#,
            r#""spin(mix(panel, #ff0000, 30), 180)""#,
            r#""readable(cover)""#,
        ] {
            let inks: Inks = serde_json::from_str(text)?;
            assert_eq!(serde_json::to_string(&inks)?, text);
        }
        Ok(())
    }

    #[test]
    fn functions_are_applied_from_the_inside_out() {
        let palette = Theme::default().palette(Color(0x00_00_ff));
        let painted = |text| Ink::parse(text).map(|ink| palette.paint(ink));
        assert_eq!(painted("cover"), Some(Color(0x00_00_ff)));
        assert_eq!(painted("spin(cover, 120)"), Some(Color(0xff_00_00)));
        assert_eq!(
            painted("darker(mix(#ffffff, window, 50), 50)"),
            Some(Color(0x40_40_40))
        );
    }

    #[test]
    fn wrong_inks_are_refused() {
        for text in [
            "",
            "red",
            "accent 140%",
            "accent 40",
            "accent 4% x",
            "#12",
            "lighter(accent)",
            "lighter(accent, 200)",
            "mix(accent, 20)",
            "readable(accent, 3)",
            "lighter(accent, 20",
            "glow(accent, 20)",
            "soft(soft(soft(soft(accent, 1), 1), 1), 1)",
        ] {
            assert!(Ink::parse(text).is_none(), "{text}");
        }
        assert!(serde_json::from_str::<Inks>("[]").is_err());
        assert!(serde_json::from_str::<Inks>("3").is_err());
    }
}
