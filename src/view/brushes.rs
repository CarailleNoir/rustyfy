use rustyfy_theme::{Color, Ink, Inks, Palette};
use slint::Brush;
use slint::private_unstable_api::re_exports::{GradientStop, LinearGradientBrush};

const SHEEN: f32 = 0.28;
const REFLECTION: f32 = 0.06;

pub fn brush(inks: &Inks, palette: &Palette, angle: u16, shine: u16) -> Brush {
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

pub fn gradient(angle: u16, stops: impl IntoIterator<Item = (slint::Color, f32)>) -> Brush {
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

pub fn glare(share: f32) -> slint::Color {
    slint::Color::from_argb_f32(share.clamp(0.0, 1.0), 1.0, 1.0, 1.0)
}

pub fn shade(ink: Ink, palette: &Palette) -> slint::Color {
    tone(palette.paint(ink)).with_alpha(ink.opacity())
}

pub fn tone(color: Color) -> slint::Color {
    let [red, green, blue] = color.channels();
    slint::Color::from_rgb_u8(red, green, blue)
}
