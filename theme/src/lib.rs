mod backdrop;
mod catalogue;
mod color;
mod fault;
mod glass;
pub mod guide;
mod ink;
mod measure;
mod parts;
pub mod reference;
mod text;

use std::fmt;

use serde::de::IgnoredAny;
use serde::{Deserialize, Deserializer, Serialize};

pub use backdrop::{Backdrop, Light, MOST_LIGHTS, Source};
pub use catalogue::Catalogue;
pub use color::Color;
pub use fault::Fault;
pub use glass::{Pane, Plate, Zone, Zones};
pub use ink::{Ink, Inks, Palette, Tone};
pub use measure::Measure;
pub use parts::{Finish, Part, Parts, Style};
pub use text::Text;

pub const MAX_BYTES: usize = 24 * 1024;
const READABLE: f32 = 4.5;
const LEGIBLE: f32 = 2.5;
const SOLID: f32 = 0.6;
const HIGH_EDGE: f32 = 0.04;
const LOW_EDGE: f32 = 0.95;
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
    pub colors: Colors,
    #[serde(default)]
    pub shape: Shape,
    #[serde(default)]
    pub layout: Layout,
    #[serde(default)]
    pub font: Text<48>,
    #[serde(default, skip_serializing_if = "Lettering::is_empty")]
    pub text: Lettering,
    #[serde(default, skip_serializing_if = "Backdrop::is_empty")]
    pub backdrop: Backdrop,
    #[serde(default, skip_serializing_if = "Zones::is_empty")]
    pub zones: Zones,
    #[serde(default, skip_serializing_if = "Parts::is_empty")]
    pub parts: Parts,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Schema;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "kebab-case")]
pub struct Lettering {
    pub title_font: Text<48>,
    pub title_weight: Measure<400, 900>,
    pub weight: Measure<300, 700>,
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
    pub panels: Measure<0, 40>,
    pub covers: Measure<0, 40>,
    pub buttons: Measure<0, 24>,
    pub gap: Measure<0, 32>,
    pub rows: Measure<48, 72>,
    pub cards: Measure<120, 200>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "kebab-case")]
pub struct Layout {
    pub library: Side,
    pub player: Edge,
    #[serde(skip_serializing_if = "is_attached")]
    pub player_margin: Measure<0, 40>,
    #[serde(skip_serializing_if = "is_whole")]
    pub player_width: Measure<50, 100>,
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
    Format(Fault),
    Nameless,
    Reserved,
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
            schema: Schema,
            text: Lettering::default(),
            backdrop: Backdrop::default(),
            zones: Zones::default(),
            parts: Parts::default(),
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

impl Default for Lettering {
    fn default() -> Self {
        Self {
            title_font: Text::default(),
            title_weight: Measure::new(700),
            weight: Measure::new(400),
        }
    }
}

impl Lettering {
    fn is_empty(&self) -> bool {
        self == &Self::default()
    }
}

impl<'de> Deserialize<'de> for Schema {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        IgnoredAny::deserialize(deserializer).map(|_| Self)
    }
}

#[allow(clippy::trivially_copy_pass_by_ref)]
fn is_attached(margin: &Measure<0, 40>) -> bool {
    margin.get() == 0
}

#[allow(clippy::trivially_copy_pass_by_ref)]
fn is_whole(width: &Measure<50, 100>) -> bool {
    width.get() == 100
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
            player_margin: Measure::new(0),
            player_width: Measure::new(100),
            gradients: true,
        }
    }
}

impl Theme {
    pub fn parse(text: &str) -> Result<Self, ThemeError> {
        if text.len() > MAX_BYTES {
            return Err(ThemeError::TooLarge);
        }
        let theme: Self =
            serde_json::from_str(text).map_err(|error| ThemeError::Format(error.into()))?;
        let slug = theme.slug();
        if slug.is_empty() {
            return Err(ThemeError::Nameless);
        }
        if RESERVED.contains(&slug.as_str()) {
            return Err(ThemeError::Reserved);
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
            .map_or(Ok(()), |(place, ..)| Err(ThemeError::Unreadable(place)))?;
        self.zones_legibility()?;
        self.parts_legibility()
    }

    fn zones_legibility(&self) -> Result<(), ThemeError> {
        let palette = self.palette(self.colors.panel);
        let menu = self.plate(Zone::Menu).fill;
        let clashes = |inks: &Inks, behind: Color| {
            inks.iter().any(|ink| {
                let color = palette.color(ink.tone).over(behind, ink.opacity());
                ink.opacity() >= SOLID && self.colors.text.contrast(color) < LEGIBLE
            })
        };
        if clashes(&menu, self.colors.panel) {
            return Err(ThemeError::Unreadable("texte sur les menus"));
        }
        let backdrop = &self.backdrop;
        if backdrop.source != Source::Colors || backdrop.dim.get() != 0 {
            return Ok(());
        }
        let edges = [
            (Zone::Top, HIGH_EDGE, "texte sur le décor, barre du haut"),
            (Zone::Player, LOW_EDGE, "texte sur le décor, lecteur"),
        ];
        for (zone, height, place) in edges {
            let faint = [0.0, 0.5, 1.0].into_iter().any(|across| {
                let behind = self.backdrop_color(&palette, across, height);
                self.colors.text.contrast(behind) < LEGIBLE
            });
            if self.is_bare(zone) && faint {
                return Err(ThemeError::Unreadable(place));
            }
        }
        Ok(())
    }

    fn backdrop_color(&self, palette: &Palette, across: f32, down: f32) -> Color {
        let shade = |ink: Ink| {
            palette
                .color(ink.tone)
                .over(self.colors.window, ink.opacity())
        };
        let inks: Vec<Color> = self.backdrop.fill.iter().map(shade).collect();
        let (sine, cosine) = f32::from(self.backdrop.angle.get()).to_radians().sin_cos();
        let way = (across - 0.5) * sine - (down - 0.5) * cosine;
        let place = (0.5 + way / (sine.abs() + cosine.abs())).clamp(0.0, 1.0);
        let last = inks.len().saturating_sub(1);
        let mut step = 0;
        let mut rest = place * f32::from(u16::try_from(last).unwrap_or_default());
        while rest > 1.0 && step + 1 < last {
            rest -= 1.0;
            step += 1;
        }
        match (inks.get(step), inks.get(step + 1)) {
            (Some(near), Some(far)) => far.over(*near, rest.min(1.0)),
            (Some(only), None) => *only,
            _ => self.colors.window,
        }
    }

    fn parts_legibility(&self) -> Result<(), ThemeError> {
        let parts = [
            (Part::Bubbles, "texte sur les bulles"),
            (Part::Chips, "texte sur les filtres"),
            (Part::Buttons, "texte sur les boutons"),
            (Part::Cards, "texte sur les cartes"),
            (Part::Tiles, "texte sur les raccourcis"),
            (Part::Songs, "texte sur les lignes"),
            (Part::Fields, "texte sur les champs"),
        ];
        let palette = self.palette(self.colors.panel);
        for (part, place) in parts {
            let finish = self.finish(part);
            for ink in finish.fill.iter().chain(finish.hover.iter()) {
                let share = ink.opacity();
                let color = palette.color(ink.tone).over(self.colors.panel, share);
                if share >= SOLID && self.colors.text.contrast(color) < LEGIBLE {
                    return Err(ThemeError::Unreadable(place));
                }
            }
        }
        Ok(())
    }

    pub fn palette(&self, cover: Color) -> Palette {
        Palette {
            colors: self.colors,
            cover,
        }
    }

    pub fn needed_contrasts(&self) -> [(Color, f32); 2] {
        [(self.colors.text, READABLE), (self.colors.subdued, LEGIBLE)]
    }

    pub fn follows_cover(&self) -> bool {
        let json = self.to_json();
        json.contains("\"cover\"") || json.contains("\"cover ")
    }

    pub fn is_light(&self) -> bool {
        self.colors.panel.luminance() > self.colors.text.luminance()
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_default()
    }

    pub fn to_file(&self, schema: &str) -> String {
        let json = self.to_json();
        let body = json.strip_prefix('{').unwrap_or(&json);
        format!("{{\n  \"$schema\": \"{schema}\",{body}\n")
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
