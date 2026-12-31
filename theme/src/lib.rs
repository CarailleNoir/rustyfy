mod catalogue;
mod color;
mod measure;
mod text;

use std::fmt;

use serde::{Deserialize, Serialize};

pub use catalogue::Catalogue;
pub use color::Color;
pub use measure::Measure;
pub use text::Text;

pub const MAX_BYTES: usize = 8 * 1024;
const READABLE: f32 = 4.5;
const LEGIBLE: f32 = 2.5;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Theme {
    pub name: Text<32>,
    #[serde(default)]
    pub author: Text<32>,
    #[serde(default)]
    pub description: Text<100>,
    #[serde(default)]
    pub colors: Colors,
    #[serde(default)]
    pub shape: Shape,
    #[serde(default)]
    pub layout: Layout,
    #[serde(default)]
    pub font: Text<48>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "kebab-case")]
pub struct Colors {
    pub window: Color,
    pub panel: Color,
    pub surface: Color,
    pub raised: Color,
    pub menu: Color,
    pub selected: Color,
    pub text: Color,
    pub subdued: Color,
    pub track: Color,
    pub accent: Color,
    pub on_accent: Color,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "kebab-case")]
pub struct Shape {
    pub panels: Measure<0, 24>,
    pub covers: Measure<0, 24>,
    pub buttons: Measure<0, 24>,
    pub gap: Measure<0, 24>,
    pub rows: Measure<48, 72>,
    pub cards: Measure<120, 200>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "kebab-case")]
pub struct Layout {
    pub library: Side,
    pub player: Edge,
    pub gradients: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Side {
    #[default]
    Left,
    Right,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Edge {
    #[default]
    Bottom,
    Top,
}

#[derive(Debug)]
pub enum ThemeError {
    TooLarge,
    Format(serde_json::Error),
    Nameless,
    Anonymous,
    Unreadable(&'static str),
}

impl Default for Theme {
    fn default() -> Self {
        Self {
            name: Text::cleaned("Spotify"),
            author: Text::cleaned("Rustyfy"),
            description: Text::cleaned("L'apparence d'origine"),
            colors: Colors::default(),
            shape: Shape::default(),
            layout: Layout::default(),
            font: Text::default(),
        }
    }
}

impl Default for Colors {
    fn default() -> Self {
        Self {
            window: Color(0x00_00_00),
            panel: Color(0x12_12_12),
            surface: Color(0x1f_1f_1f),
            raised: Color(0x2a_2a_2a),
            menu: Color(0x28_28_28),
            selected: Color(0x47_47_47),
            text: Color(0xff_ff_ff),
            subdued: Color(0xb3_b3_b3),
            track: Color(0x4d_4d_4d),
            accent: Color(0x1e_d7_60),
            on_accent: Color(0x00_00_00),
        }
    }
}

impl Default for Shape {
    fn default() -> Self {
        Self {
            panels: Measure::new(8),
            covers: Measure::new(4),
            buttons: Measure::new(16),
            gap: Measure::new(8),
            rows: Measure::new(56),
            cards: Measure::new(154),
        }
    }
}

impl Default for Layout {
    fn default() -> Self {
        Self {
            library: Side::Left,
            player: Edge::Bottom,
            gradients: true,
        }
    }
}

impl Theme {
    pub fn parse(text: &str) -> Result<Self, ThemeError> {
        if text.len() > MAX_BYTES {
            return Err(ThemeError::TooLarge);
        }
        let theme: Self = serde_json::from_str(text).map_err(ThemeError::Format)?;
        if theme.slug().is_empty() {
            return Err(ThemeError::Nameless);
        }
        Ok(theme)
    }

    pub fn review(&self) -> Result<(), ThemeError> {
        if self.author.is_empty() {
            return Err(ThemeError::Anonymous);
        }
        self.legibility()
    }

    pub fn legibility(&self) -> Result<(), ThemeError> {
        let colors = &self.colors;
        let pairs = [
            ("texte sur panneau", colors.text, colors.panel, READABLE),
            ("texte sur fenêtre", colors.text, colors.window, READABLE),
            ("texte sur menu", colors.text, colors.menu, READABLE),
            (
                "texte secondaire sur panneau",
                colors.subdued,
                colors.panel,
                LEGIBLE,
            ),
            (
                "icône sur couleur principale",
                colors.on_accent,
                colors.accent,
                LEGIBLE,
            ),
        ];
        pairs
            .into_iter()
            .find(|(_, front, back, least)| front.contrast(*back) < *least)
            .map_or(Ok(()), |(place, ..)| Err(ThemeError::Unreadable(place)))
    }

    pub fn is_light(&self) -> bool {
        self.colors.panel.luminance() > self.colors.text.luminance()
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

impl fmt::Display for ThemeError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooLarge => formatter.write_str("le thème est trop gros"),
            Self::Format(error) => write!(formatter, "le thème est refusé : {error}"),
            Self::Nameless => formatter.write_str("le thème n’a pas de nom"),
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
        assert_eq!(theme.colors.accent, Color(0xff_00_00));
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
        assert!(Theme::parse(&" ".repeat(MAX_BYTES + 1)).is_err());
    }

    #[test]
    fn unreadable_themes_are_reported() {
        let mut theme = Theme::default();
        theme.colors.text = theme.colors.panel;
        assert!(matches!(theme.review(), Err(ThemeError::Unreadable(_))));
    }
}
