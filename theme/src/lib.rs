mod backdrop;
mod blend;
mod catalogue;
pub mod code;
mod color;
mod colors;
mod form;
mod glass;
pub mod guide;
mod ink;
mod legibility;
mod measure;
mod parts;
pub mod reference;
mod text;

use std::fmt;

use serde::de::IgnoredAny;
use serde::{Deserialize, Deserializer, Serialize};

pub use backdrop::{
    Backdrop, Figure, Light, MOST_LIGHTS, MOST_SHAPES, Outline, Pattern, Source, Spread,
};
pub use blend::{Blend, RECIPES, Recipe};
pub use catalogue::Catalogue;
pub use color::Color;
pub use colors::Colors;
pub use form::{
    Align, Bars, Captions, Case, Edge, Header, Hidden, Knob, Layout, Lettering, Motion, Order,
    Rail, Shape, Side, Sleeve, Stroke, Verses,
};
pub use glass::{Pane, Plate, Tones, Zone, Zones};
pub use ink::{Ink, Inks, MOST_INKS, Palette, Tone};
pub use measure::Measure;
pub use parts::{Edging, Finish, Lever, Part, Parts, Scrollbar, Sheet, Style};
pub use text::Text;

use code::Problem;
use form::is_usual;

pub const MAX_BYTES: usize = 48 * 1024;
const RESERVED: [&str; 22] = [
    "con", "prn", "aux", "nul", "com1", "com2", "com3", "com4", "com5", "com6", "com7", "com8",
    "com9", "lpt1", "lpt2", "lpt3", "lpt4", "lpt5", "lpt6", "lpt7", "lpt8", "lpt9",
];

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Theme {
    #[serde(rename = "$schema", default, skip_serializing)]
    schema: Schema,
    pub name: Text<32>,
    #[serde(default)]
    pub author: Text<32>,
    #[serde(default)]
    pub description: Text<100>,
    #[serde(default)]
    pub colors: Colors<Ink>,
    #[serde(default)]
    pub shape: Shape,
    #[serde(default)]
    pub layout: Layout,
    #[serde(default)]
    pub font: Text<48>,
    #[serde(default, skip_serializing_if = "is_usual")]
    pub text: Lettering,
    #[serde(default, skip_serializing_if = "Backdrop::is_empty")]
    pub backdrop: Backdrop,
    #[serde(default, skip_serializing_if = "Zones::is_empty")]
    pub zones: Zones,
    #[serde(default, skip_serializing_if = "Parts::is_empty")]
    pub parts: Parts,
    #[serde(default, skip_serializing_if = "is_usual")]
    pub bars: Bars,
    #[serde(default, skip_serializing_if = "is_usual")]
    pub lyrics: Verses,
    #[serde(default, skip_serializing_if = "is_usual")]
    pub motion: Motion,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Schema;

#[derive(Debug)]
pub enum ThemeError {
    TooLarge,
    Format(Fault),
    Nameless,
    Reserved,
    Anonymous,
    Unreadable(&'static str),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fault {
    pub line: usize,
    pub column: usize,
    pub message: String,
}

impl Fault {
    fn new(text: &str, problem: &Problem) -> Self {
        let (line, column) = code::position(text, problem.span.start);
        Self {
            line: line + 1,
            column: column + 1,
            message: problem.message.clone(),
        }
    }
}

impl Default for Theme {
    fn default() -> Self {
        Self {
            schema: Schema,
            name: Text::cleaned("Spotify"),
            author: Text::cleaned("Rustyfy"),
            description: Text::cleaned("L'apparence d'origine"),
            colors: Colors::default(),
            shape: Shape::default(),
            layout: Layout::default(),
            font: Text::default(),
            text: Lettering::default(),
            backdrop: Backdrop::default(),
            zones: Zones::default(),
            parts: Parts::default(),
            bars: Bars::default(),
            lyrics: Verses::default(),
            motion: Motion::default(),
        }
    }
}

impl<'de> Deserialize<'de> for Schema {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        IgnoredAny::deserialize(deserializer).map(|_| Self)
    }
}

impl Theme {
    pub fn parse(text: &str) -> Result<Self, ThemeError> {
        if text.len() > MAX_BYTES {
            return Err(ThemeError::TooLarge);
        }
        let reading = code::read(text);
        if let Some(problem) = reading.problems.iter().find(|problem| problem.grave) {
            return Err(ThemeError::Format(Fault::new(text, problem)));
        }
        let theme: Self = serde_json::from_value(reading.value).map_err(|error| {
            ThemeError::Format(Fault {
                line: 0,
                column: 0,
                message: error.to_string(),
            })
        })?;
        let slug = theme.slug();
        if slug.is_empty() {
            return Err(ThemeError::Nameless);
        }
        if RESERVED.contains(&slug.as_str()) {
            return Err(ThemeError::Reserved);
        }
        Ok(theme)
    }

    pub fn palette(&self, cover: Color) -> Palette {
        self.colors.palette(cover)
    }

    pub fn follows_cover(&self) -> bool {
        let json = self.to_json();
        json.match_indices("cover").any(|(start, word)| {
            let before = json[..start].chars().next_back();
            let after = json[start + word.len()..].chars().next();
            let edge = |letter: Option<char>| {
                letter.is_some_and(|letter| matches!(letter, '"' | ' ' | '(' | ')' | ','))
            };
            edge(before) && edge(after)
        })
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_default()
    }

    pub fn slug(&self) -> String {
        let words = self.name.as_str().to_lowercase();
        let plain: String = words.chars().map(plain_letter).collect();
        plain
            .split(|letter: char| !letter.is_ascii_alphanumeric())
            .filter(|word| !word.is_empty())
            .collect::<Vec<_>>()
            .join("-")
    }
}

fn plain_letter(letter: char) -> char {
    match letter {
        'à' | 'â' | 'ä' | 'á' | 'ã' => 'a',
        'ç' => 'c',
        'é' | 'è' | 'ê' | 'ë' => 'e',
        'î' | 'ï' | 'í' => 'i',
        'ô' | 'ö' | 'ó' | 'õ' => 'o',
        'ù' | 'û' | 'ü' | 'ú' => 'u',
        'ñ' => 'n',
        other => other,
    }
}

impl fmt::Display for Fault {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.line == 0 {
            formatter.write_str(&self.message)
        } else {
            write!(formatter, "ligne {} : {}", self.line, self.message)
        }
    }
}

impl fmt::Display for ThemeError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooLarge => formatter.write_str("le thème est trop gros"),
            Self::Format(error) => write!(formatter, "{error}"),
            Self::Nameless => formatter.write_str("le thème n’a pas de nom"),
            Self::Reserved => formatter.write_str("Windows refuse ce nom de fichier"),
            Self::Anonymous => formatter.write_str("il manque le nom de l’auteur"),
            Self::Unreadable(place) => write!(formatter, "illisible : {place}"),
        }
    }
}

impl std::error::Error for ThemeError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_theme_survives_a_round_trip() -> Result<(), ThemeError> {
        let theme = Theme::default();
        theme.review()?;
        assert_eq!(Theme::parse(&theme.to_json())?, theme);
        Ok(())
    }

    #[test]
    fn missing_parts_come_from_the_default() -> Result<(), ThemeError> {
        let theme = Theme::parse(r##"{"name":"Été","colors":{"accent":"#ff0000"}}"##)?;
        assert_eq!(theme.colors.accent, Ink::plain(0xff_00_00, 100));
        assert_eq!(theme.colors.panel, Colors::default().panel);
        assert_eq!(theme.slug(), "ete");
        Ok(())
    }

    #[test]
    fn anything_that_is_not_a_setting_is_refused() {
        for text in [
            r#"{"name":"a","script":"x"}"#,
            r#"{"name":"a","colors":{"accent":"url(http://x)"}}"#,
            r#"{"name":"a","shape":{"gap":900}}"#,
            r#"{"name":"a","layout":{"player":"nowhere"}}"#,
            r#"{"name":"<b>a</b>"}"#,
            r#"{"name":"..","font":""}"#,
            r#"{"name":"a","font":"../../x"}"#,
            r#"{"name":""}"#,
        ] {
            assert!(Theme::parse(text).is_err(), "{text}");
        }
        assert!(Theme::parse(r#"{"$schema":"x","name":"a"}"#).is_ok());
        assert!(Theme::parse(&" ".repeat(MAX_BYTES + 1)).is_err());
    }

    #[test]
    fn unreadable_themes_are_reported() {
        let mut theme = Theme::default();
        theme.colors.text = theme.colors.panel;
        assert!(matches!(theme.review(), Err(ThemeError::Unreadable(_))));
    }

    #[test]
    fn old_themes_have_no_scene_and_keep_their_look() {
        let theme = Theme::default();
        assert!(!theme.is_scenic());
        assert!(Part::ALL.iter().all(|part| !theme.is_restyled(*part)));
        assert!(!theme.to_json().contains("zones"));
    }

    #[test]
    fn zones_and_parts_inherit_from_all() -> Result<(), ThemeError> {
        let theme = Theme::parse(
            r#"{"name":"a","zones":{"all":{"blur":30,"fill":"panel 40%"},"page":{"blur":10}},
                "parts":{"all":{"fill":"text 8%"},"chips":{"radius":3}}}"#,
        )?;
        let page = theme.plate(Zone::Page);
        assert_eq!((page.blur, page.fill), (10, Inks::one(Tone::Panel, 40)));
        assert_eq!(theme.plate(Zone::Menu).blur, 30);
        assert_eq!(theme.plate(Zone::Player).blur, 0);
        let chips = theme.finish(Part::Chips);
        assert_eq!(chips.radius, Some(3));
        assert_eq!(chips.hover, Inks::one(Tone::Text, 18));
        assert_eq!(
            theme.finish(Part::Songs),
            Theme::default().finish(Part::Songs)
        );
        Ok(())
    }

    #[test]
    fn unreadable_parts_are_reported() -> Result<(), ThemeError> {
        let theme = Theme::parse(r##"{"name":"a","parts":{"chips":{"fill":"#ffffff"}}}"##)?;
        assert!(theme.legibility().is_err());
        Ok(())
    }
}
