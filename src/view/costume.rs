use rustyfy_theme::{Color, Edge, Finish, Ink, Inks, Palette, Part, Side, Theme, Zone};
use slint::private_unstable_api::re_exports::{GradientStop, LinearGradientBrush};
use slint::{Brush, Global};

use crate::ui::{AppWindow, Finish as Look, Theme as Dress};

const NATURAL: f32 = -1.0;
const SHEEN: f32 = 0.28;
const REFLECTION: f32 = 0.06;
const SLAB_SHEEN: f32 = 0.16;
const SLAB_SHADOW: f32 = 24.0;
const HOVER: f32 = 0.12;
const DISTINCT: f32 = 2.5;
const SEEN: f32 = 1.7;

pub fn dress(window: &AppWindow, theme: &Theme, cover: Color) {
    let view = Dress::get(window);
    let (colors, shape, layout) = (&theme.colors, &theme.shape, &theme.layout);
    view.set_window(tone(colors.window));
    view.set_panel(tone(colors.panel));
    view.set_surface(tone(colors.surface));
    view.set_raised(tone(colors.raised));
    view.set_menu(tone(colors.menu));
    view.set_selected(tone(colors.selected));
    view.set_text(tone(colors.text));
    view.set_subdued(tone(colors.subdued));
    view.set_track(tone(colors.track));
    view.set_accent(tone(colors.accent));
    view.set_on_accent(tone(colors.on_accent));
    view.set_light(theme.is_light());
    let white = Color(0xff_ff_ff);
    let knob = if white.contrast(colors.accent) >= SEEN {
        white
    } else {
        colors.on_accent
    };
    view.set_knob(tone(knob));
    view.set_library_radius(theme.plate(Zone::Library).radius.into());
    view.set_page_radius(theme.plate(Zone::Page).radius.into());
    view.set_side_radius(theme.plate(Zone::Side).radius.into());
    view.set_library_border(theme.plate(Zone::Library).border.into());
    view.set_page_border(theme.plate(Zone::Page).border.into());
    view.set_side_border(theme.plate(Zone::Side).border.into());
    view.set_cover_radius(shape.covers.get().into());
    view.set_button_radius(shape.buttons.get().into());
    view.set_gap(shape.gap.get().into());
    view.set_row(shape.rows.get().into());
    view.set_card(shape.cards.get().into());
    view.set_library_right(layout.library == Side::Right);
    view.set_player_top(layout.player == Edge::Top);
    view.set_player_margin(layout.player_margin.get().into());
    view.set_player_width(f32::from(layout.player_width.get()) / 100.0);
    view.set_top_inset(if theme.is_bare(Zone::Top) {
        0.0
    } else {
        shape.gap.get().into()
    });
    view.set_gradients(layout.gradients);
    view.set_chosen_font(theme.font.as_str().trim().into());
    view.set_chosen_title(theme.text.title_font.as_str().trim().into());
    view.set_title_weight(theme.text.title_weight.get().into());
    view.set_weight(theme.text.weight.get().into());
    dress_parts(&view, theme, &theme.palette(cover));
}

fn dress_parts(view: &Dress<'_>, theme: &Theme, palette: &Palette) {
    let look = |part| look(theme, palette, part);
    view.set_bubble(look(Part::Bubbles));
    view.set_chip(look(Part::Chips));
    view.set_button(look(Part::Buttons));
    view.set_play(look(Part::Play));
    view.set_tile(look(Part::Tiles));
    view.set_song(look(Part::Songs));
    view.set_entry(look(Part::Entries));
    view.set_field(look(Part::Fields));
    view.set_album(look(Part::Cards));
    view.set_slab(slab(theme, palette));
}

fn look(theme: &Theme, palette: &Palette, part: Part) -> Look {
    let finish = theme.finish(part);
    let paint = |inks: &Inks| brush(inks, palette, finish.angle, finish.shine);
    let hover = if part == Part::Play && !theme.is_restyled(part) {
        accented(theme)
    } else {
        paint(&finish.hover)
    };
    Look {
        fill: paint(&finish.fill),
        hover,
        active: paint(&finish.active),
        active_hover: paint(&finish.active_hover),
        on_active: tone(readable(theme, palette, part, &finish)),
        border: finish.border.into(),
        border_fill: shade(finish.border_fill, palette),
        border_hover: shade(finish.border_hover, palette),
        shadow: finish.shadow.into(),
        shadow_fill: shade(finish.shadow_fill, palette),
        radius: finish.radius.map_or(NATURAL, f32::from),
    }
}

fn accented(theme: &Theme) -> Brush {
    let accent = tone(theme.colors.accent);
    Brush::SolidColor(if theme.is_light() {
        accent.darker(HOVER)
    } else {
        accent.brighter(HOVER)
    })
}

fn readable(theme: &Theme, palette: &Palette, part: Part, finish: &Finish) -> Color {
    let colors = &theme.colors;
    let (preferred, inks) = if part == Part::Play {
        (colors.on_accent, &finish.fill)
    } else {
        (colors.panel, &finish.active)
    };
    let weakest = |front: Color| {
        inks.iter()
            .map(|ink| front.contrast(palette.color(ink.tone).over(colors.panel, ink.opacity())))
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

fn slab(theme: &Theme, palette: &Palette) -> Look {
    let plate = theme.plate(Zone::Menu);
    let shine = f32::from(plate.shine) / 100.0;
    let (border, border_fill) = if plate.border > 0 {
        (plate.border, shade(plate.border_fill, palette))
    } else {
        (u16::from(plate.shine > 0), glare(shine * 0.45))
    };
    let (shadow, shadow_fill) = if plate.shadow > 0 {
        (plate.shadow.into(), shade(plate.shadow_fill, palette))
    } else {
        let depth = if theme.is_light() { 0x33 } else { 0x80 };
        (SLAB_SHADOW, slint::Color::from_argb_u8(depth, 0, 0, 0))
    };
    let sheen = [(glare(shine * SLAB_SHEEN), 0.0), (glare(0.0), 0.5)];
    Look {
        fill: brush(&plate.fill, palette, plate.angle, 0),
        hover: gradient(180, sheen),
        border: border.into(),
        border_fill,
        shadow,
        shadow_fill,
        radius: plate.radius.into(),
        ..Look::default()
    }
}

fn brush(inks: &Inks, palette: &Palette, angle: u16, shine: u16) -> Brush {
    let shades: Vec<slint::Color> = inks.iter().map(|ink| shade(ink, palette)).collect();
    let shine = f32::from(shine) / 100.0;
    match shades.as_slice() {
        [only] if shine <= 0.0 => Brush::SolidColor(*only),
        [only] => gradient(
            angle,
            [
                (lightened(*only, shine * SHEEN), 0.0),
                (*only, 0.5),
                (lightened(*only, shine * REFLECTION), 1.0),
            ],
        ),
        shades => {
            let ranks = (1_u16..).map(f32::from);
            let last = f32::from(u16::try_from(shades.len()).unwrap_or(2)) - 1.0;
            let stops = shades.iter().zip(ranks).map(|(color, rank)| {
                let color = if rank < 1.5 {
                    lightened(*color, shine * SHEEN)
                } else {
                    *color
                };
                (color, (rank - 1.0) / last)
            });
            gradient(angle, stops)
        }
    }
}

fn gradient(angle: u16, stops: impl IntoIterator<Item = (slint::Color, f32)>) -> Brush {
    let stops = stops
        .into_iter()
        .map(|(color, position)| GradientStop { color, position });
    Brush::LinearGradient(LinearGradientBrush::new(angle.into(), stops))
}

fn lightened(color: slint::Color, share: f32) -> slint::Color {
    let own = f32::from(color.alpha()) / 255.0;
    let alpha = share + own * (1.0 - share);
    if alpha <= 0.0 {
        return color;
    }
    let channel = |value: u8| (share + f32::from(value) / 255.0 * own * (1.0 - share)) / alpha;
    slint::Color::from_argb_f32(
        alpha,
        channel(color.red()),
        channel(color.green()),
        channel(color.blue()),
    )
}

fn glare(share: f32) -> slint::Color {
    slint::Color::from_argb_f32(share.clamp(0.0, 1.0), 1.0, 1.0, 1.0)
}

fn shade(ink: Ink, palette: &Palette) -> slint::Color {
    tone(palette.color(ink.tone)).with_alpha(ink.opacity())
}

pub fn tone(color: Color) -> slint::Color {
    let [red, green, blue] = color.channels();
    slint::Color::from_rgb_u8(red, green, blue)
}
