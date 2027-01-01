use serde::{Deserialize, Serialize};

use crate::form::is_usual;
use crate::{Ink, Inks, Measure, Theme, Tone};

const CLEAR: u8 = 0;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "kebab-case")]
pub struct Style {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fill: Option<Inks>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hover: Option<Inks>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub active: Option<Inks>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub angle: Option<Measure<0, 360>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shine: Option<Measure<0, 100>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub border: Option<Measure<0, 4>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub border_fill: Option<Ink>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shadow: Option<Measure<0, 40>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shadow_fill: Option<Ink>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub radius: Option<Measure<0, 44>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<Ink>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text_hover: Option<Ink>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text_active: Option<Ink>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "kebab-case")]
pub struct Sheet {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fill: Option<Ink>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<Ink>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub border: Option<Measure<0, 4>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub border_fill: Option<Ink>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shadow: Option<Measure<0, 40>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shadow_fill: Option<Ink>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub radius: Option<Measure<0, 24>>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "kebab-case")]
pub struct Edging {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub border: Option<Measure<0, 6>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub border_fill: Option<Ink>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shadow: Option<Measure<0, 40>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shadow_fill: Option<Ink>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "kebab-case")]
pub struct Scrollbar {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fill: Option<Ink>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hover: Option<Ink>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub width: Option<Measure<2, 12>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub radius: Option<Measure<0, 6>>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "kebab-case")]
pub struct Lever {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fill: Option<Ink>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub active: Option<Ink>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub knob: Option<Ink>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub radius: Option<Measure<0, 12>>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "kebab-case")]
pub struct Parts {
    #[serde(skip_serializing_if = "Style::is_empty")]
    pub all: Style,
    #[serde(skip_serializing_if = "Style::is_empty")]
    pub bubbles: Style,
    #[serde(skip_serializing_if = "Style::is_empty")]
    pub chips: Style,
    #[serde(skip_serializing_if = "Style::is_empty")]
    pub buttons: Style,
    #[serde(skip_serializing_if = "Style::is_empty")]
    pub play: Style,
    #[serde(skip_serializing_if = "Style::is_empty")]
    pub cards: Style,
    #[serde(skip_serializing_if = "Style::is_empty")]
    pub tiles: Style,
    #[serde(skip_serializing_if = "Style::is_empty")]
    pub rows: Style,
    #[serde(skip_serializing_if = "Style::is_empty")]
    pub fields: Style,
    #[serde(skip_serializing_if = "Style::is_empty")]
    pub player_play: Style,
    #[serde(skip_serializing_if = "is_usual")]
    pub covers: Edging,
    #[serde(skip_serializing_if = "is_usual")]
    pub tips: Sheet,
    #[serde(skip_serializing_if = "is_usual")]
    pub notices: Sheet,
    #[serde(skip_serializing_if = "is_usual")]
    pub scrollbars: Scrollbar,
    #[serde(skip_serializing_if = "is_usual")]
    pub switches: Lever,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Bubbles,
    Chips,
    Buttons,
    Play,
    PlayerPlay,
    Cards,
    Tiles,
    Songs,
    Entries,
    Fields,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Finish {
    pub fill: Inks,
    pub hover: Inks,
    pub active: Inks,
    pub active_hover: Inks,
    pub angle: u16,
    pub shine: u16,
    pub border: u16,
    pub border_fill: Ink,
    pub border_hover: Ink,
    pub shadow: u16,
    pub shadow_fill: Ink,
    pub radius: Option<u16>,
    pub text: Option<Ink>,
    pub text_hover: Option<Ink>,
    pub text_active: Option<Ink>,
}

impl Style {
    pub fn is_empty(&self) -> bool {
        self == &Self::default()
    }
}

impl Parts {
    pub fn is_empty(&self) -> bool {
        self == &Self::default()
    }

    fn of(&self, part: Part) -> &Style {
        match part {
            Part::Bubbles => &self.bubbles,
            Part::Chips => &self.chips,
            Part::Buttons => &self.buttons,
            Part::Play => &self.play,
            Part::PlayerPlay => &self.player_play,
            Part::Cards => &self.cards,
            Part::Tiles => &self.tiles,
            Part::Songs | Part::Entries => &self.rows,
            Part::Fields => &self.fields,
        }
    }
}

impl Part {
    pub const ALL: [Self; 10] = [
        Self::Bubbles,
        Self::Chips,
        Self::Buttons,
        Self::Play,
        Self::PlayerPlay,
        Self::Cards,
        Self::Tiles,
        Self::Songs,
        Self::Entries,
        Self::Fields,
    ];

    fn shares_with_all(self) -> bool {
        !matches!(
            self,
            Self::Play | Self::PlayerPlay | Self::Songs | Self::Entries
        )
    }

    fn finish(self) -> Finish {
        let one = Inks::one;
        let (fill, hover, active, active_hover) = match self {
            Self::Bubbles => (
                one(Tone::Surface, 100),
                one(Tone::Raised, 100),
                one(Tone::Raised, 100),
                one(Tone::Raised, 100),
            ),
            Self::Chips => (
                one(Tone::Text, 10),
                one(Tone::Text, 16),
                one(Tone::Text, 100),
                one(Tone::Text, 100),
            ),
            Self::Buttons => (
                one(Tone::Text, CLEAR),
                one(Tone::Text, CLEAR),
                one(Tone::Text, 100),
                one(Tone::Text, 100),
            ),
            Self::Play => (
                one(Tone::Accent, 100),
                one(Tone::Accent, 100),
                one(Tone::Accent, 100),
                one(Tone::Accent, 100),
            ),
            Self::PlayerPlay => (
                one(Tone::Text, 100),
                one(Tone::Text, 100),
                one(Tone::Text, 100),
                one(Tone::Text, 100),
            ),
            Self::Cards | Self::Songs => (
                one(Tone::Text, CLEAR),
                one(Tone::Text, 10),
                one(Tone::Text, 10),
                one(Tone::Text, 16),
            ),
            Self::Tiles => (
                one(Tone::Text, 12),
                one(Tone::Text, 20),
                one(Tone::Text, 20),
                one(Tone::Text, 20),
            ),
            Self::Entries => (
                one(Tone::Surface, CLEAR),
                one(Tone::Surface, 100),
                one(Tone::Raised, 100),
                one(Tone::Selected, 100),
            ),
            Self::Fields => (
                one(Tone::Text, 10),
                one(Tone::Text, 14),
                one(Tone::Text, 14),
                one(Tone::Text, 14),
            ),
        };
        let bordered = self == Self::Buttons;
        Finish {
            fill,
            hover,
            active,
            active_hover,
            angle: 180,
            shine: 0,
            border: u16::from(bordered),
            border_fill: Ink::new(Tone::Text, 45),
            border_hover: Ink::new(Tone::Text, 100),
            shadow: 0,
            shadow_fill: Ink::plain(0, 30),
            radius: None,
            text: None,
            text_hover: None,
            text_active: None,
        }
    }
}

impl Theme {
    pub fn is_restyled(&self, part: Part) -> bool {
        !self.parts.of(part).is_empty() || (part.shares_with_all() && !self.parts.all.is_empty())
    }

    pub fn finish(&self, part: Part) -> Finish {
        let own = self.parts.of(part);
        let nothing = Style::default();
        let shared = if part.shares_with_all() {
            &self.parts.all
        } else {
            &nothing
        };
        macro_rules! pick {
            ($field:ident) => {
                own.$field.as_ref().or(shared.$field.as_ref())
            };
        }
        let usual = part.finish();
        let fill = pick!(fill).cloned();
        let hover = match (pick!(hover), &fill) {
            (Some(hover), _) => hover.clone(),
            (None, Some(fill)) => fill.stronger(),
            (None, None) => usual.hover,
        };
        let (active, active_hover) = match pick!(active) {
            Some(active) => (active.clone(), active.stronger()),
            None => (usual.active, usual.active_hover),
        };
        let shine = pick!(shine).map_or(usual.shine, |value| value.get());
        let lit = Ink::plain(0xff_ff_ff, u8::try_from(shine / 2).unwrap_or(50));
        let bordered = pick!(border_fill).copied();
        let (border_fill, border_hover) = match bordered {
            Some(border) => (border, border),
            None if shine > 0 => (lit, lit),
            None => (usual.border_fill, usual.border_hover),
        };
        let border = match pick!(border) {
            Some(border) => border.get(),
            None if shine > 0 || bordered.is_some() => 1,
            None => usual.border,
        };
        Finish {
            fill: fill.unwrap_or(usual.fill),
            hover,
            active,
            active_hover,
            angle: pick!(angle).map_or(usual.angle, |value| value.get()),
            shine,
            border,
            border_fill,
            border_hover,
            shadow: pick!(shadow).map_or(usual.shadow, |value| value.get()),
            shadow_fill: pick!(shadow_fill).copied().unwrap_or(usual.shadow_fill),
            radius: pick!(radius).map(|value| value.get()),
            text: pick!(text).copied(),
            text_hover: pick!(text_hover).or(pick!(text)).copied(),
            text_active: pick!(text_active).copied(),
        }
    }
}
