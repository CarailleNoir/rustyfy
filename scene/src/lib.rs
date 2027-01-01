mod brush;
mod canvas;
mod figure;
mod legible;
mod math;
mod motif;
mod plate;

use std::num::NonZero;
use std::thread;

use rustyfy_theme::{Measure, Palette, Source, Theme, Zone};

pub use canvas::Picture;

use crate::brush::{Brush, Tint};
use crate::canvas::{Canvas, Fit, Rgb};
use crate::figure::Shape;
use crate::legible::Guard;
use crate::math::{byte, ease, mix, noise, whole};
use crate::motif::Motif;
use crate::plate::{Behind, Glass};

const COARSE: f32 = 4.0;
const FEWEST_CELLS: f32 = 8.0;
const MOST_THREADS: usize = 8;
const ROWS_EACH: usize = 64;
const GRAIN: f32 = 26.0;
const CHANNELS: usize = 3;
const SHADE: f32 = 0.62;
const SHADE_FADE: f32 = 28.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Area {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

#[derive(Clone, Copy)]
pub struct Frame {
    pub width: u32,
    pub height: u32,
    pub scale: f32,
}

#[derive(Clone, Copy, Default)]
pub struct Decor<'a> {
    pub cover: Option<Picture<'a>>,
    pub wallpaper: Option<Picture<'a>>,
}

impl Frame {
    fn coarse(self) -> (f32, usize, usize) {
        let cell = (COARSE * self.scale).max(1.0);
        let cells =
            |pixels: u32| math::index((whole(pixels as usize) / cell).max(FEWEST_CELLS).ceil());
        (cell, cells(self.width), cells(self.height))
    }
}

pub fn render(
    theme: &Theme,
    palette: &Palette,
    frame: Frame,
    decor: Decor<'_>,
    zones: &[(Zone, Area)],
    pixels: &mut [u8],
) {
    let width = frame.width as usize;
    if width == 0 || frame.height == 0 {
        return;
    }
    let wallpaper = decor.wallpaper.filter(|picture| !picture.is_empty());
    let decor = Decor { wallpaper, ..decor };
    let backdrop = backdrop(theme, palette, frame, decor);
    let drawing = Drawing::new(theme, palette, frame, decor);
    let glasses: Vec<Glass> = zones
        .iter()
        .filter(|(zone, area)| !theme.is_bare(*zone) && area.width >= 1.0 && area.height >= 1.0)
        .map(|(zone, area)| {
            let guard = Guard::new(theme, palette, *zone);
            Glass::new(&theme.plate(*zone), palette, *area, frame.scale, guard)
        })
        .collect();
    let canvases = blurred(&backdrop, &drawing, &glasses, frame.scale);
    let veils: Vec<Shade> = zones
        .iter()
        .filter(|(zone, _)| wallpaper.is_some() && theme.is_bare(*zone))
        .map(|(_, area)| Shade::new(*area, frame.scale))
        .collect();
    let sharp = wallpaper.map(|picture| {
        let fit = Fit::cover(whole(width), whole(frame.height as usize), picture);
        (picture, fit)
    });
    let dim = Tint {
        color: palette.colors.window.channels().map(f32::from),
        share: f32::from(theme.backdrop.dim.get()) / 100.0,
    };
    let grain = f32::from(theme.backdrop.grain.get()) / 100.0 * GRAIN;
    let (cell, ..) = frame.coarse();
    let row = |y: usize, line: &mut [u8]| {
        let middle = whole(y) + 0.5;
        let mut colors: Vec<Rgb> = (0..width)
            .map(|x| {
                let place = whole(x) + 0.5;
                match sharp {
                    Some((picture, fit)) => {
                        let (left, top) = fit.place(place, middle);
                        dim.over(picture.sample(left, top))
                    }
                    None => backdrop.sample(place / cell, middle / cell),
                }
            })
            .collect();
        drawing.paint(middle, 1.0, &mut colors);
        for veil in &veils {
            veil.cover(middle, &mut colors, dim.color);
        }
        let clean = (!drawing.is_empty() || sharp.is_some()).then(|| colors.clone());
        for glass in &glasses {
            glass.shade(middle, &mut colors);
        }
        for (glass, canvas) in glasses.iter().zip(&canvases) {
            let behind = Behind {
                canvas,
                cell,
                sharp: clean.as_deref(),
            };
            glass.paint(middle, &mut colors, &behind);
        }
        for (x, (target, color)) in line
            .as_chunks_mut::<CHANNELS>()
            .0
            .iter_mut()
            .zip(&colors)
            .enumerate()
        {
            let speck = noise(x, y);
            let shift = speck + (speck - 0.5) * grain;
            *target = color.map(|channel| byte(channel + shift));
        }
    };
    in_parallel(pixels, width * CHANNELS, row);
}

struct Drawing {
    motif: Option<Motif>,
    shapes: Vec<Shape>,
    middle: (f32, f32),
}

impl Drawing {
    fn new(theme: &Theme, palette: &Palette, frame: Frame, decor: Decor<'_>) -> Self {
        let look = &theme.backdrop;
        let (width, height) = (whole(frame.width as usize), whole(frame.height as usize));
        let shown = decor.wallpaper.is_none();
        Self {
            motif: Motif::new(look, palette, frame.scale).filter(|_| shown),
            shapes: look
                .shapes
                .iter()
                .filter(|_| shown)
                .map(|figure| Shape::new(figure, palette, width, height, frame.scale))
                .collect(),
            middle: (width / 2.0, height / 2.0),
        }
    }

    fn is_empty(&self) -> bool {
        self.motif.is_none() && self.shapes.is_empty()
    }

    fn paint(&self, y: f32, cell: f32, colors: &mut [Rgb]) {
        if let Some(motif) = &self.motif {
            for (place, color) in colors.iter_mut().enumerate() {
                let x = (whole(place) + 0.5) * cell;
                *color = motif.over(x - self.middle.0, y - self.middle.1, cell, *color);
            }
        }
        for shape in &self.shapes {
            shape.paint(y, cell, colors);
        }
    }
}

struct Shade {
    top: f32,
    bottom: f32,
    fade: f32,
}

impl Shade {
    fn new(area: Area, scale: f32) -> Self {
        Self {
            top: area.y * scale,
            bottom: (area.y + area.height) * scale,
            fade: SHADE_FADE * scale,
        }
    }

    fn cover(&self, y: f32, colors: &mut [Rgb], window: Rgb) {
        let outside = (self.top - y).max(y - self.bottom).max(0.0);
        if outside >= self.fade {
            return;
        }
        let share = SHADE * ease(1.0 - outside / self.fade);
        for color in colors {
            *color = mix(*color, window, share);
        }
    }
}

fn in_parallel(pixels: &mut [u8], stride: usize, row: impl Fn(usize, &mut [u8]) + Sync) {
    let rows = pixels.len() / stride;
    let helpers = thread::available_parallelism()
        .map_or(1, NonZero::get)
        .min(MOST_THREADS)
        .min(rows / ROWS_EACH + 1);
    let share = rows.div_ceil(helpers).max(1);
    let row = &row;
    thread::scope(|scope| {
        for (part, lines) in pixels.chunks_mut(share * stride).enumerate() {
            scope.spawn(move || {
                for (y, line) in lines.chunks_exact_mut(stride).enumerate() {
                    row(part * share + y, line);
                }
            });
        }
    });
}

fn backdrop(theme: &Theme, palette: &Palette, frame: Frame, decor: Decor<'_>) -> Canvas {
    let (cell, width, height) = frame.coarse();
    let look = &theme.backdrop;
    let window = palette.colors.window.channels().map(f32::from);
    let share = f32::from(look.dim.get()) / 100.0;
    if let Some(picture) = decor.wallpaper {
        let mut canvas = Canvas::covered(width, height, picture);
        canvas.veil(window, share);
        return canvas;
    }
    let cover = decor
        .cover
        .filter(|picture| look.source == Source::Cover && !picture.is_empty());
    let mut canvas = if let Some(picture) = cover {
        let mut canvas = Canvas::covered(width, height, picture);
        canvas.blur(f32::from(look.blur.get()) * 2.0 * frame.scale / cell);
        canvas.saturate(look.saturation.get());
        canvas
    } else {
        let (across, down) = (whole(width), whole(height));
        let brush = Brush::new(
            look.fill.as_slice(),
            palette,
            look.angle.get(),
            across,
            down,
        )
        .spread(look.gradient);
        Canvas::paint(width, height, |x, y| brush.at(x, y).over(window))
    };
    canvas.veil(window, share);
    for light in &look.lights {
        let tint = Tint::of(light.color, palette);
        let (across, down) = (whole(width), whole(height));
        let (left, top) = (
            f32::from(light.x.get()) / 100.0 * across,
            f32::from(light.y.get()) / 100.0 * down,
        );
        let reach = f32::from(light.size.get()) / 100.0 * across;
        for (place, pixel) in canvas.pixels.iter_mut().enumerate() {
            let (x, y) = (whole(place % width) + 0.5, whole(place / width) + 0.5);
            let far = (x - left).hypot(y - top) / reach;
            if far < 1.0 {
                *pixel = mix(*pixel, tint.color, tint.share * ease(1.0 - far));
            }
        }
    }
    canvas.darken_edges(f32::from(Measure::or(look.vignette, 0)) / 100.0);
    canvas
}

fn blurred(backdrop: &Canvas, drawing: &Drawing, glasses: &[Glass], scale: f32) -> Vec<Canvas> {
    let cell = (COARSE * scale).max(1.0);
    let mut backdrop = backdrop.clone();
    if !drawing.is_empty() && !glasses.is_empty() {
        let width = backdrop.width;
        for (y, line) in backdrop.pixels.chunks_exact_mut(width).enumerate() {
            drawing.paint((whole(y) + 0.5) * cell, cell, line);
        }
    }
    glasses
        .iter()
        .map(|glass| {
            let mut canvas = backdrop.clone();
            canvas.blur(glass.blur / cell);
            canvas.saturate(glass.saturation);
            canvas
        })
        .collect()
}

pub fn frost(
    theme: &Theme,
    palette: &Palette,
    shot: Picture<'_>,
    scale: f32,
) -> (u32, u32, Vec<u8>) {
    let frame = Frame {
        width: shot.width,
        height: shot.height,
        scale,
    };
    let (cell, width, height) = frame.coarse();
    let plate = theme.plate(Zone::Menu);
    let guard = Guard::new(theme, palette, Zone::Menu);
    let mut canvas = Canvas::covered(width, height, shot);
    canvas.blur(f32::from(plate.blur) * scale / cell);
    canvas.saturate(plate.saturation);
    let tints: Vec<Tint> = plate
        .fill
        .iter()
        .map(|ink| Tint::of(ink, palette))
        .collect();
    let mut bytes = Vec::with_capacity(width * height * CHANNELS);
    for color in &canvas.pixels {
        let mut mixed = [0.0; 3];
        for tint in &tints {
            for (sum, channel) in mixed.iter_mut().zip(tint.over(*color)) {
                *sum += channel / whole(tints.len());
            }
        }
        bytes.extend(guard.protect(mixed).map(byte));
    }
    let side = |cells: usize| u32::try_from(cells).unwrap_or(1);
    (side(width), side(height), bytes)
}

#[cfg(test)]
mod tests {
    use rustyfy_theme::Color;

    use super::*;

    const TOP: Area = Area {
        x: 0.0,
        y: 0.0,
        width: 200.0,
        height: 1.0,
    };

    fn painted(text: &str, decor: Decor<'_>) -> Option<Vec<u8>> {
        let theme = Theme::parse(text).ok()?;
        let frame = Frame {
            width: 200,
            height: 120,
            scale: 1.0,
        };
        let page = Area {
            x: 40.0,
            y: 30.0,
            width: 120.0,
            height: 60.0,
        };
        let mut pixels = vec![0; 200 * 120 * CHANNELS];
        render(
            &theme,
            &theme.palette(Color(0)),
            frame,
            decor,
            &[(Zone::Page, page), (Zone::Top, TOP)],
            &mut pixels,
        );
        Some(pixels)
    }

    fn at(pixels: &[u8], x: usize, y: usize) -> [i32; 3] {
        let start = (y * 200 + x) * CHANNELS;
        [0, 1, 2].map(|channel| i32::from(pixels.get(start + channel).copied().unwrap_or(0)))
    }

    #[test]
    fn a_solid_zone_covers_the_backdrop() {
        let pixels = painted(
            r##"{"name":"a","backdrop":{"fill":"#ff0000"},"zones":{"all":{"fill":"#102030"}}}"##,
            Decor::default(),
        )
        .unwrap_or_default();
        assert!(at(&pixels, 5, 5)[0] > 250);
        let inside = at(&pixels, 100, 60);
        assert!((inside[0] - 16).abs() <= 1 && (inside[2] - 48).abs() <= 1);
    }

    #[test]
    fn a_white_wallpaper_is_darkened_under_white_text() {
        let white = vec![255; 16 * 16 * 4];
        let picture = Picture {
            width: 16,
            height: 16,
            rgba: &white,
        };
        let decor = Decor {
            wallpaper: Some(picture),
            cover: None,
        };
        let text = r#"{"name":"a","zones":{"all":{"fill":"panel 5%","blur":10}}}"#;
        let pixels = painted(text, decor).unwrap_or_default();
        assert!(at(&pixels, 5, 0)[0] < 130);
        assert!(at(&pixels, 5, 110)[0] > 250);
        assert!(at(&pixels, 100, 60)[0] < 130);
    }

    #[test]
    fn extreme_themes_never_crash() {
        let text = r##"{"name":"a","backdrop":{"grain":100,"lights":[{"color":"cover","x":100,"y":0,"size":150}]},
            "zones":{"all":{"fill":["#ffffff 0%","accent"],"angle":360,"blur":80,"saturation":250,
            "refraction":100,"shine":100,"border":4,"shadow":60,"radius":44}}}"##;
        assert!(painted(text, Decor::default()).is_some());
        let theme = Theme::parse(text).unwrap_or_default();
        for (width, height) in [(1, 1), (3, 900), (900, 2)] {
            let frame = Frame {
                width,
                height,
                scale: 2.5,
            };
            let area = Area {
                x: -20.0,
                y: -20.0,
                width: 5000.0,
                height: 5000.0,
            };
            let mut pixels = vec![0; width as usize * height as usize * CHANNELS];
            let palette = theme.palette(Color(0));
            let zones = [
                (Zone::Page, area),
                (Zone::Side, Area { width: 2.0, ..area }),
            ];
            render(
                &theme,
                &palette,
                frame,
                Decor::default(),
                &zones,
                &mut pixels,
            );
        }
    }

    #[test]
    fn frost_keeps_the_shape_of_the_window() {
        let theme = Theme::default();
        let shot = vec![90; 400 * 200 * 4];
        let picture = Picture {
            width: 400,
            height: 200,
            rgba: &shot,
        };
        let (width, height, bytes) = frost(&theme, &theme.palette(Color(0)), picture, 1.0);
        assert_eq!((width, height), (100, 50));
        assert_eq!(bytes.len(), 100 * 50 * CHANNELS);
    }
}
