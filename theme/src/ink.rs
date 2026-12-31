use std::fmt;

use serde::de::{Error, SeqAccess, Visitor};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::{Color, Colors};

const MOST_INKS: usize = 5;
const HOVER: u8 = 10;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ink {
    pub tone: Tone,
    pub strength: u8,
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
    pub colors: Colors,
    pub cover: Color,
}

impl Tone {
    pub const NAMES: [(&'static str, Self); 12] = [
        ("window", Self::Window),
        ("panel", Self::Panel),
        ("surface", Self::Surface),
        ("raised", Self::Raised),
        ("menu", Self::Menu),
        ("selected", Self::Selected),
        ("text", Self::Text),
        ("subdued", Self::Subdued),
        ("track", Self::Track),
        ("accent", Self::Accent),
        ("on-accent", Self::OnAccent),
        ("cover", Self::Cover),
    ];

    fn parse(text: &str) -> Option<Self> {
        if text.starts_with('#') {
            return Color::parse(text).map(Self::Plain);
        }
        Self::NAMES
            .iter()
            .find(|(name, _)| *name == text)
            .map(|(_, tone)| *tone)
    }
}

impl Palette {
    pub fn color(&self, tone: Tone) -> Color {
        let colors = &self.colors;
        match tone {
            Tone::Plain(color) => color,
            Tone::Window => colors.window,
            Tone::Panel => colors.panel,
            Tone::Surface => colors.surface,
            Tone::Raised => colors.raised,
            Tone::Menu => colors.menu,
            Tone::Selected => colors.selected,
            Tone::Text => colors.text,
            Tone::Subdued => colors.subdued,
            Tone::Track => colors.track,
            Tone::Accent => colors.accent,
            Tone::OnAccent => colors.on_accent,
            Tone::Cover => self.cover,
        }
    }
}

impl Ink {
    pub const fn new(tone: Tone, strength: u8) -> Self {
        Self { tone, strength }
    }

    pub const fn plain(color: u32, strength: u8) -> Self {
        Self::new(Tone::Plain(Color(color)), strength)
    }

    pub fn parse(text: &str) -> Option<Self> {
        let mut words = text.split_whitespace();
        let tone = Tone::parse(words.next()?)?;
        let strength = match words.next() {
            Some(share) => share.strip_suffix('%')?.parse().ok()?,
            None => 100,
        };
        (strength <= 100 && words.next().is_none()).then_some(Self { tone, strength })
    }

    pub fn opacity(self) -> f32 {
        f32::from(self.strength) / 100.0
    }

    fn stronger(self) -> Self {
        let strength = self.strength.saturating_add(HOVER).min(100);
        Self { strength, ..self }
    }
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

    pub fn set_strength(&mut self, strength: u8) {
        for ink in &mut self.0 {
            ink.strength = strength.min(100);
        }
    }
}

impl fmt::Display for Ink {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let name = Tone::NAMES.iter().find(|(_, tone)| *tone == self.tone);
        match (self.tone, name) {
            (Tone::Plain(color), _) => write!(formatter, "{color}")?,
            (_, Some((name, _))) => formatter.write_str(name)?,
            _ => {}
        }
        if self.strength < 100 {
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

    #[test]
    fn inks_are_written_the_way_they_are_read() -> Result<(), serde_json::Error> {
        for text in [
            r##""#ff0000""##,
            r#""accent 40%""#,
            r##"["#ffffff 20%","on-accent"]"##,
        ] {
            let inks: Inks = serde_json::from_str(text)?;
            assert_eq!(serde_json::to_string(&inks)?, text);
        }
        Ok(())
    }

    #[test]
    fn wrong_inks_are_refused() {
        for text in ["", "red", "accent 140%", "accent 40", "accent 4% x", "#12"] {
            assert!(Ink::parse(text).is_none(), "{text}");
        }
        assert!(serde_json::from_str::<Inks>("[]").is_err());
        assert!(serde_json::from_str::<Inks>("3").is_err());
    }
}
