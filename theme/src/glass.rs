use serde::{Deserialize, Serialize};

use crate::{Ink, Inks, Measure, Theme, Tone};

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "kebab-case")]
pub struct Pane {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fill: Option<Inks>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub angle: Option<Measure<0, 360>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub blur: Option<Measure<0, 80>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub saturation: Option<Measure<0, 250>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub refraction: Option<Measure<0, 100>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shine: Option<Measure<0, 100>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub border: Option<Measure<0, 4>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub border_fill: Option<Ink>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shadow: Option<Measure<0, 60>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shadow_fill: Option<Ink>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub radius: Option<Measure<0, 44>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<Ink>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub subdued: Option<Ink>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub accent: Option<Ink>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "kebab-case")]
pub struct Zones {
    #[serde(skip_serializing_if = "Pane::is_empty")]
    pub all: Pane,
    #[serde(skip_serializing_if = "Pane::is_empty")]
    pub top: Pane,
    #[serde(skip_serializing_if = "Pane::is_empty")]
    pub library: Pane,
    #[serde(skip_serializing_if = "Pane::is_empty")]
    pub page: Pane,
    #[serde(skip_serializing_if = "Pane::is_empty")]
    pub side: Pane,
    #[serde(skip_serializing_if = "Pane::is_empty")]
    pub player: Pane,
    #[serde(skip_serializing_if = "Pane::is_empty")]
    pub menu: Pane,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Zone {
    Top,
    Library,
    Page,
    Side,
    Player,
    Menu,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Plate {
    pub fill: Inks,
    pub angle: u16,
    pub blur: u16,
    pub saturation: u16,
    pub refraction: u16,
    pub shine: u16,
    pub border: u16,
    pub border_fill: Ink,
    pub shadow: u16,
    pub shadow_fill: Ink,
    pub radius: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tones {
    pub text: Ink,
    pub subdued: Ink,
    pub accent: Ink,
}

impl Pane {
    pub fn is_empty(&self) -> bool {
        self == &Self::default()
    }

    fn is_clear(&self) -> bool {
        let glass = Self {
            text: None,
            subdued: None,
            accent: None,
            ..self.clone()
        };
        glass.is_empty()
    }
}

impl Zones {
    pub const EACH: [Zone; 6] = [
        Zone::Top,
        Zone::Library,
        Zone::Page,
        Zone::Side,
        Zone::Player,
        Zone::Menu,
    ];

    fn is_clear(&self) -> bool {
        self.all.is_clear() && Self::EACH.iter().all(|zone| self.of(*zone).is_clear())
    }

    pub fn is_empty(&self) -> bool {
        self == &Self::default()
    }

    pub fn of(&self, zone: Zone) -> &Pane {
        match zone {
            Zone::Top => &self.top,
            Zone::Library => &self.library,
            Zone::Page => &self.page,
            Zone::Side => &self.side,
            Zone::Player => &self.player,
            Zone::Menu => &self.menu,
        }
    }
}

impl Theme {
    pub fn is_scenic(&self) -> bool {
        !self.backdrop.is_empty() || !self.zones.is_clear()
    }

    pub fn is_bare(&self, zone: Zone) -> bool {
        matches!(zone, Zone::Top | Zone::Player) && self.zones.of(zone).is_clear()
    }

    pub fn tones(&self, zone: Zone) -> Tones {
        let (own, shared) = (self.zones.of(zone), &self.zones.all);
        let pick = |own: Option<Ink>, shared: Option<Ink>, tone| {
            own.or(shared).unwrap_or(Ink::new(tone, 100))
        };
        Tones {
            text: pick(own.text, shared.text, Tone::Text),
            subdued: pick(own.subdued, shared.subdued, Tone::Subdued),
            accent: pick(own.accent, shared.accent, Tone::Accent),
        }
    }

    pub fn plate(&self, zone: Zone) -> Plate {
        let own = self.zones.of(zone);
        let nothing = Pane::default();
        let shared = if self.is_bare(zone) {
            &nothing
        } else {
            &self.zones.all
        };
        macro_rules! pick {
            ($field:ident) => {
                own.$field.as_ref().or(shared.$field.as_ref())
            };
        }
        macro_rules! number {
            ($field:ident, $default:expr) => {
                pick!($field).map_or($default, |value| value.get())
            };
        }
        let panels = self.shape.panels.get();
        let (fill, radius) = match zone {
            _ if self.is_bare(zone) => (Inks::one(Tone::Window, 0), 0),
            Zone::Menu => (Inks::one(Tone::Menu, 100), panels.clamp(4, 12)),
            _ => (Inks::one(Tone::Panel, 100), panels),
        };
        Plate {
            fill: pick!(fill).cloned().unwrap_or(fill),
            angle: number!(angle, 180),
            blur: number!(blur, 0),
            saturation: number!(saturation, 100),
            refraction: number!(refraction, 0),
            shine: number!(shine, 0),
            border: number!(border, 0),
            border_fill: pick!(border_fill)
                .copied()
                .unwrap_or(Ink::new(Tone::Text, 15)),
            shadow: number!(shadow, 0),
            shadow_fill: pick!(shadow_fill).copied().unwrap_or(Ink::plain(0, 40)),
            radius: number!(radius, radius),
        }
    }
}
