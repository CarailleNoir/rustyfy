use rustyfy_theme::{
    Align, Captions, Case, Color, Edge, Finish, Header, Hidden, Ink, Inks, Knob, Measure, Order,
    Palette, Part, Rail, Sheet, Side, Sleeve, Stroke, Theme, Tone, Zone,
};
use slint::{Brush, Global};

use super::brushes::{brush, glare, gradient, shade, tone};
use crate::ui::{
    AppWindow, Bars, Edging, Finish as Look, Leaf, Lever, Rail as Scrollbar, Theme as Dress, Tones,
    Verse,
};

const NATURAL: f32 = -1.0;
const SLAB_SHEEN: f32 = 0.16;
const SLAB_SHADOW: f32 = 24.0;
const HOVER: f32 = 0.12;
const DISTINCT: f32 = 2.5;
const SEEN: f32 = 1.7;
const WHITE: Color = Color(0xff_ff_ff);
const PLAYER_HEIGHT: u16 = 88;
const PAGE_MARGIN: u16 = 40;
const PAST: f32 = 0.7;
const COMING: f32 = 0.5;

struct Tailor<'a> {
    theme: &'a Theme,
    palette: Palette,
}

pub fn dress(window: &AppWindow, theme: &Theme, cover: Color) {
    let view = Dress::get(window);
    let tailor = Tailor {
        theme,
        palette: theme.palette(cover),
    };
    tailor.color(&view);
    tailor.shape(&view);
    tailor.arrange(&view);
    tailor.letter(&view);
    tailor.finish(&view);
    tailor.detail(&view);
}

pub fn tones(theme: &Theme, palette: &Palette, zone: Zone) -> Tones {
    let tones = theme.tones(zone);
    Tones {
        text: shade(tones.text, palette),
        subdued: shade(tones.subdued, palette),
        accent: shade(tones.accent, palette),
    }
}

fn pixels<const LEAST: u16, const MOST: u16>(own: Option<Measure<LEAST, MOST>>, usual: u16) -> f32 {
    Measure::or(own, usual).into()
}

impl Tailor<'_> {
    fn shade(&self, ink: Ink) -> slint::Color {
        shade(ink, &self.palette)
    }

    fn or(&self, own: Option<Ink>, tone: Tone, strength: u8) -> slint::Color {
        self.shade(own.unwrap_or(Ink::new(tone, strength)))
    }

    fn brush(&self, inks: &Inks) -> Brush {
        brush(inks, &self.palette, 90, 0)
    }

    fn tones(&self, zone: Zone) -> Tones {
        tones(self.theme, &self.palette, zone)
    }

    fn color(&self, view: &Dress<'_>) {
        let colors = &self.palette.colors;
        view.set_window(tone(colors.window));
        view.set_panel(tone(colors.panel));
        view.set_surface(tone(colors.surface));
        view.set_raised(tone(colors.raised));
        view.set_menu(tone(colors.menu));
        view.set_selected(tone(colors.selected));
        view.set_track(tone(colors.track));
        view.set_on_accent(tone(colors.on_accent));
        view.set_light(self.theme.is_light());
        let page = self.tones(Zone::Page);
        view.set_text(page.text);
        view.set_subdued(page.subdued);
        view.set_accent(page.accent);
        view.set_top_tones(self.tones(Zone::Top));
        view.set_library_tones(self.tones(Zone::Library));
        view.set_side_tones(self.tones(Zone::Side));
        view.set_player_tones(self.tones(Zone::Player));
        view.set_menu_tones(self.tones(Zone::Menu));
    }

    fn shape(&self, view: &Dress<'_>) {
        let (theme, shape) = (self.theme, &self.theme.shape);
        let plate = |zone| theme.plate(zone);
        view.set_library_radius(plate(Zone::Library).radius.into());
        view.set_page_radius(plate(Zone::Page).radius.into());
        view.set_side_radius(plate(Zone::Side).radius.into());
        view.set_library_border(plate(Zone::Library).border.into());
        view.set_page_border(plate(Zone::Page).border.into());
        view.set_side_border(plate(Zone::Side).border.into());
        view.set_cover_radius(shape.covers.get().into());
        view.set_button_radius(shape.buttons.get().into());
        view.set_gap(shape.gap.get().into());
        view.set_row(shape.rows.get().into());
        view.set_card(shape.cards.get().into());
        view.set_icons(pixels(shape.icons, 100) / 100.0);
        view.set_sleeve_style(match shape.cover_style {
            Sleeve::Square => 0,
            Sleeve::Circle => 1,
            Sleeve::Disc => 2,
        });
        let covers = &theme.parts.covers;
        view.set_sleeve(Edging {
            border: pixels(covers.border, covers.border_fill.map_or(0, |_| 1)),
            border_fill: self.or(covers.border_fill, Tone::Text, 20),
            shadow: pixels(covers.shadow, 0),
            shadow_fill: self.shade(covers.shadow_fill.unwrap_or(Ink::plain(0, 50))),
        });
    }

    fn arrange(&self, view: &Dress<'_>) {
        let (theme, layout) = (self.theme, &self.theme.layout);
        view.set_library_right(layout.library == Side::Right);
        view.set_player_top(layout.player == Edge::Top);
        view.set_player_margin(layout.player_margin.get().into());
        view.set_player_width(f32::from(layout.player_width.get()) / 100.0);
        view.set_player_height(pixels(layout.player_height, PLAYER_HEIGHT));
        view.set_player_order(match layout.player_order {
            Order::Classic => 0,
            Order::ControlsFirst => 1,
            Order::Mirror => 2,
        });
        view.set_progress_edge(layout.player_progress == Rail::Edge);
        view.set_library_width(pixels(layout.library_width, 0));
        view.set_side_width(pixels(layout.side_width, 0));
        view.set_page_margin(pixels(layout.page_margin, PAGE_MARGIN));
        view.set_header_center(layout.header == Header::Center);
        view.set_dots(layout.captions == Captions::Dots);
        view.set_hide_shortcuts(layout.hides(Hidden::Shortcuts));
        view.set_hide_numbers(layout.hides(Hidden::Numbers));
        view.set_hide_album(layout.hides(Hidden::Album));
        view.set_hide_explicit(layout.hides(Hidden::Explicit));
        view.set_hide_artist(layout.hides(Hidden::Artist));
        view.set_top_inset(if theme.is_bare(Zone::Top) {
            0.0
        } else {
            theme.shape.gap.get().into()
        });
        view.set_gradients(layout.gradients);
        let speed = pixels(theme.motion.speed, 100);
        view.set_pace(if speed > 0.0 { 100.0 / speed } else { 0.0 });
        view.set_lift(pixels(theme.motion.lift, 0));
    }

    fn letter(&self, view: &Dress<'_>) {
        let (theme, text) = (self.theme, &self.theme.text);
        view.set_chosen_font(theme.font.as_str().trim().into());
        view.set_chosen_title(text.title_font.as_str().trim().into());
        view.set_title_weight(text.title_weight.get().into());
        view.set_weight(text.weight.get().into());
        view.set_letter(pixels(text.size, 100) / 100.0);
        view.set_title_case(match text.title_case {
            Case::Normal => 0,
            Case::Upper => 1,
            Case::Lower => 2,
        });
        view.set_title_spacing(pixels(text.title_spacing, 0));
        view.set_title_italic(text.title_italic);
        view.set_verse(self.verse());
    }

    fn verse(&self) -> Verse {
        let verses = &self.theme.lyrics;
        let behind = verses.fill.as_ref().and_then(|fill| fill.iter().next());
        let usual = behind.map_or(WHITE, |ink| {
            let panel = self.palette.colors.panel;
            let fill = self.palette.paint(ink).over(panel, ink.opacity());
            fill.readable()
        });
        let active = verses.active.map_or(tone(usual), |ink| self.shade(ink));
        let fainter = |own: Option<Ink>, share: f32| {
            own.map_or(active.with_alpha(share), |ink| self.shade(ink))
        };
        Verse {
            font: verses.font.as_str().trim().into(),
            size: pixels(verses.size, 0),
            weight: Measure::or(verses.weight, 700).into(),
            spacing: pixels(verses.spacing, 14),
            align: match verses.align {
                Align::Left => 0,
                Align::Center => 1,
                Align::Right => 2,
            },
            filled: verses.fill.is_some(),
            fill: verses
                .fill
                .as_ref()
                .map(|fill| brush(fill, &self.palette, 180, 0))
                .unwrap_or_default(),
            colored: verses.fill.is_some()
                || verses.active.is_some()
                || verses.past.is_some()
                || verses.coming.is_some(),
            active,
            past: fainter(verses.past, PAST),
            coming: fainter(verses.coming, COMING),
        }
    }

    fn finish(&self, view: &Dress<'_>) {
        view.set_bubble(self.look(Part::Bubbles));
        view.set_chip(self.look(Part::Chips));
        view.set_button(self.look(Part::Buttons));
        view.set_play(self.look(Part::Play));
        view.set_player_play(self.look(Part::PlayerPlay));
        view.set_tile(self.look(Part::Tiles));
        view.set_song(self.look(Part::Songs));
        view.set_entry(self.look(Part::Entries));
        view.set_field(self.look(Part::Fields));
        view.set_album(self.look(Part::Cards));
        view.set_slab(self.slab());
    }

    fn look(&self, part: Part) -> Look {
        let mut finish = self.theme.finish(part);
        let restyled = self.theme.is_restyled(part);
        if part == Part::PlayerPlay && !restyled {
            let text = self.theme.tones(Zone::Player).text;
            for inks in [&mut finish.fill, &mut finish.hover, &mut finish.active] {
                *inks = text.into();
            }
        }
        let paint = |inks: &Inks| brush(inks, &self.palette, finish.angle, finish.shine);
        let hover = if part == Part::Play && !restyled {
            self.accented()
        } else {
            paint(&finish.hover)
        };
        let usual = self.theme.tones(Zone::Page).text;
        Look {
            fill: paint(&finish.fill),
            hover,
            active: paint(&finish.active),
            active_hover: paint(&finish.active_hover),
            on_active: self.chosen(part, &finish),
            border: finish.border.into(),
            border_fill: self.shade(finish.border_fill),
            border_hover: self.shade(finish.border_hover),
            shadow: finish.shadow.into(),
            shadow_fill: self.shade(finish.shadow_fill),
            radius: finish.radius.map_or(NATURAL, f32::from),
            text: self.shade(finish.text.unwrap_or(usual)),
            text_hover: self.shade(finish.text_hover.unwrap_or(usual)),
            own_text: finish.text.is_some() || finish.text_hover.is_some(),
        }
    }

    fn accented(&self) -> Brush {
        let accent = tone(self.palette.colors.accent);
        Brush::SolidColor(if self.theme.is_light() {
            accent.darker(HOVER)
        } else {
            accent.brighter(HOVER)
        })
    }

    fn chosen(&self, part: Part, finish: &Finish) -> slint::Color {
        let own = match part {
            Part::Play | Part::PlayerPlay => finish.text,
            _ => finish.text_active,
        };
        match (own, part) {
            (Some(own), _) => self.shade(own),
            (None, Part::Songs) => self.shade(self.theme.tones(Zone::Page).accent),
            (None, Part::Entries) => {
                self.shade(finish.text.unwrap_or(self.theme.tones(Zone::Library).text))
            }
            (None, _) => tone(self.readable(part, finish)),
        }
    }

    fn readable(&self, part: Part, finish: &Finish) -> Color {
        let colors = &self.palette.colors;
        let (preferred, inks) = match part {
            Part::Play => (colors.on_accent, &finish.fill),
            Part::PlayerPlay => (colors.panel, &finish.fill),
            _ => (colors.panel, &finish.active),
        };
        let weakest = |front: Color| {
            inks.iter()
                .map(|ink| {
                    let back = self.palette.paint(ink).over(colors.panel, ink.opacity());
                    front.contrast(back)
                })
                .fold(f32::MAX, f32::min)
        };
        if weakest(preferred) >= DISTINCT {
            return preferred;
        }
        [colors.text, colors.panel, colors.on_accent, colors.window]
            .into_iter()
            .max_by(|one, two| weakest(*one).total_cmp(&weakest(*two)))
            .unwrap_or(preferred)
    }

    fn slab(&self) -> Look {
        let plate = self.theme.plate(Zone::Menu);
        let shine = f32::from(plate.shine) / 100.0;
        let (border, border_fill) = if plate.border > 0 {
            (plate.border, self.shade(plate.border_fill))
        } else {
            (u16::from(plate.shine > 0), glare(shine * 0.45))
        };
        let (shadow, shadow_fill) = if plate.shadow > 0 {
            (plate.shadow.into(), self.shade(plate.shadow_fill))
        } else {
            let depth = if self.theme.is_light() { 0x33 } else { 0x80 };
            (SLAB_SHADOW, slint::Color::from_argb_u8(depth, 0, 0, 0))
        };
        let sheen = [(glare(shine * SLAB_SHEEN), 0.0), (glare(0.0), 0.5)];
        Look {
            fill: brush(&plate.fill, &self.palette, plate.angle, 0),
            hover: gradient(180, sheen),
            border: border.into(),
            border_fill,
            shadow,
            shadow_fill,
            radius: plate.radius.into(),
            ..Look::default()
        }
    }

    fn detail(&self, view: &Dress<'_>) {
        view.set_bars(self.bars());
        let parts = &self.theme.parts;
        let round = self.theme.shape.covers.get() > 0;
        let menu = self.theme.tones(Zone::Menu).text;
        let tip = (Ink::new(Tone::Menu, 100), menu);
        view.set_tip(self.leaf(&parts.tips, tip, 1, if round { 6 } else { 0 }));
        let note = (Ink::new(Tone::Text, 100), Ink::new(Tone::Panel, 100));
        let radius = self.theme.plate(Zone::Page).radius.min(24);
        view.set_notice(self.leaf(&parts.notices, note, 0, radius));
        let scrollbar = &parts.scrollbars;
        view.set_scrollbar(Scrollbar {
            fill: self.or(scrollbar.fill, Tone::Text, 30),
            own_fill: scrollbar.fill.is_some(),
            hover: self.or(scrollbar.hover.or(scrollbar.fill), Tone::Text, 70),
            own_hover: scrollbar.hover.is_some() || scrollbar.fill.is_some(),
            width: pixels(scrollbar.width, 6),
            radius: pixels(scrollbar.radius, 0),
        });
        view.set_lever(self.lever());
    }

    fn lever(&self) -> Lever {
        let own = &self.theme.parts.switches;
        let accent = self.theme.tones(Zone::Page).accent;
        let active = own.active.unwrap_or(accent);
        let knob = if WHITE.contrast(self.palette.paint(active)) >= SEEN {
            WHITE
        } else {
            self.palette.colors.on_accent
        };
        let knob = own.knob.map_or(tone(knob), |knob| self.shade(knob));
        Lever {
            fill: self.or(own.fill, Tone::Text, 40),
            active: self.shade(active),
            rest: own.knob.map_or(tone(WHITE), |knob| self.shade(knob)),
            knob,
            radius: pixels(own.radius, 12),
        }
    }

    fn leaf(&self, own: &Sheet, (fill, text): (Ink, Ink), border: u16, radius: u16) -> Leaf {
        let border = own.border_fill.map_or(border, |_| border.max(1));
        Leaf {
            fill: self.shade(own.fill.unwrap_or(fill)),
            text: self.shade(own.text.unwrap_or(text)),
            border: pixels(own.border, border),
            border_fill: self.or(own.border_fill, Tone::Text, 10),
            shadow: pixels(own.shadow, 0),
            shadow_fill: self.shade(own.shadow_fill.unwrap_or(Ink::plain(0, 40))),
            radius: pixels(own.radius, radius),
        }
    }

    fn bars(&self) -> Bars {
        let bars = &self.theme.bars;
        let fill = bars.fill.as_ref().map(|fill| self.brush(fill));
        let hover = bars.hover.as_ref().or(bars.fill.as_ref());
        Bars {
            style: match bars.style {
                Stroke::Line => 0,
                Stroke::Blocks => 1,
                Stroke::Dots => 2,
            },
            height: pixels(bars.height, 4),
            radius: pixels(bars.radius, 2),
            own_fill: fill.is_some(),
            fill: fill.unwrap_or_default(),
            own_hover: hover.is_some(),
            hover: hover.map(|hover| self.brush(hover)).unwrap_or_default(),
            rail: self.or(bars.rail, Tone::Track, 100).into(),
            knob: match bars.knob {
                Knob::Hover => 0,
                Knob::Always => 1,
                Knob::Never => 2,
            },
            knob_size: pixels(bars.knob_size, 12),
            own_knob: bars.knob_fill.is_some(),
            knob_fill: self.or(bars.knob_fill, Tone::Text, 100),
        }
    }
}
