use serde::{Deserialize, Serialize};

use crate::{Ink, Inks, Measure, Text};

macro_rules! choices {
    ($($name:ident { $first:ident, $($other:ident),+ })*) => {
        $(
            #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
            #[serde(rename_all = "kebab-case")]
            pub enum $name {
                #[default]
                $first,
                $($other,)+
            }
        )*
    };
}

choices! {
    Side { Left, Right }
    Edge { Bottom, Top }
    Case { Normal, Upper, Lower }
    Sleeve { Square, Circle, Disc }
    Order { Classic, ControlsFirst, Mirror }
    Rail { Inside, Edge }
    Header { Side, Center }
    Captions { Windows, Dots }
    Hidden { Shortcuts, Numbers, Album, Explicit, Artist }
    Stroke { Line, Blocks, Dots }
    Knob { Hover, Always, Never }
    Align { Left, Center, Right }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "kebab-case")]
pub struct Lettering {
    pub title_font: Text<48>,
    pub title_weight: Measure<400, 900>,
    pub weight: Measure<300, 700>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size: Option<Measure<85, 115>>,
    #[serde(skip_serializing_if = "is_usual")]
    pub title_case: Case,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title_spacing: Option<Measure<0, 12>>,
    #[serde(skip_serializing_if = "is_usual")]
    pub title_italic: bool,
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
    #[serde(skip_serializing_if = "is_usual")]
    pub cover_style: Sleeve,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub icons: Option<Measure<80, 130>>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "kebab-case")]
pub struct Layout {
    pub library: Side,
    pub player: Edge,
    #[serde(skip_serializing_if = "is_attached")]
    pub player_margin: Measure<0, 40>,
    #[serde(skip_serializing_if = "is_whole")]
    pub player_width: Measure<50, 100>,
    pub gradients: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub player_height: Option<Measure<72, 120>>,
    #[serde(skip_serializing_if = "is_usual")]
    pub player_order: Order,
    #[serde(skip_serializing_if = "is_usual")]
    pub player_progress: Rail,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub library_width: Option<Measure<260, 460>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub side_width: Option<Measure<280, 460>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub page_margin: Option<Measure<16, 80>>,
    #[serde(skip_serializing_if = "is_usual")]
    pub header: Header,
    #[serde(skip_serializing_if = "is_usual")]
    pub captions: Captions,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub hide: Vec<Hidden>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "kebab-case")]
pub struct Bars {
    #[serde(skip_serializing_if = "is_usual")]
    pub style: Stroke,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub height: Option<Measure<2, 14>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub radius: Option<Measure<0, 7>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fill: Option<Inks>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hover: Option<Inks>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rail: Option<Ink>,
    #[serde(skip_serializing_if = "is_usual")]
    pub knob: Knob,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub knob_size: Option<Measure<8, 22>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub knob_fill: Option<Ink>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "kebab-case")]
pub struct Verses {
    #[serde(skip_serializing_if = "Text::is_empty")]
    pub font: Text<48>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size: Option<Measure<18, 64>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub weight: Option<Measure<300, 900>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub spacing: Option<Measure<4, 40>>,
    #[serde(skip_serializing_if = "is_usual")]
    pub align: Align,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fill: Option<Inks>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub active: Option<Ink>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub past: Option<Ink>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub coming: Option<Ink>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "kebab-case")]
pub struct Motion {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub speed: Option<Measure<0, 300>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lift: Option<Measure<0, 8>>,
}

pub fn is_usual<T: Default + PartialEq>(value: &T) -> bool {
    *value == T::default()
}

#[allow(clippy::trivially_copy_pass_by_ref)]
fn is_attached(margin: &Measure<0, 40>) -> bool {
    margin.get() == 0
}

#[allow(clippy::trivially_copy_pass_by_ref)]
fn is_whole(width: &Measure<50, 100>) -> bool {
    width.get() == 100
}

impl Default for Lettering {
    fn default() -> Self {
        Self {
            title_font: Text::default(),
            title_weight: Measure::new(700),
            weight: Measure::new(400),
            size: None,
            title_case: Case::Normal,
            title_spacing: None,
            title_italic: false,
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
            cover_style: Sleeve::Square,
            icons: None,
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
            player_height: None,
            player_order: Order::Classic,
            player_progress: Rail::Inside,
            library_width: None,
            side_width: None,
            page_margin: None,
            header: Header::Side,
            captions: Captions::Windows,
            hide: Vec::new(),
        }
    }
}

impl Layout {
    pub fn hides(&self, element: Hidden) -> bool {
        self.hide.contains(&element)
    }
}

impl<const LEAST: u16, const MOST: u16> Measure<LEAST, MOST> {
    pub fn or(own: Option<Self>, usual: u16) -> u16 {
        own.map_or(usual, Self::get)
    }
}
