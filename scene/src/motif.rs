use std::f32::consts::TAU;

use rustyfy_theme::{Backdrop, Ink, Measure, Palette, Pattern, Tone};

use crate::brush::Tint;
use crate::canvas::Rgb;
use crate::math::{index, mix, noise};

const SIZE: u16 = 24;
const WIDTH: u16 = 1;
const STRENGTH: u8 = 8;
const SLANT: f32 = 0.866_025_4;

pub struct Motif {
    pattern: Pattern,
    tint: Tint,
    size: f32,
    width: f32,
    sine: f32,
    cosine: f32,
}

impl Motif {
    pub fn new(look: &Backdrop, palette: &Palette, scale: f32) -> Option<Self> {
        let ink = look.pattern_fill.unwrap_or(Ink::new(Tone::Text, STRENGTH));
        let angle = f32::from(Measure::or(look.pattern_angle, 0));
        let (sine, cosine) = angle.to_radians().sin_cos();
        (look.pattern != Pattern::None && ink.strength > 0).then(|| Self {
            pattern: look.pattern,
            tint: Tint::of(ink, palette),
            size: f32::from(Measure::or(look.pattern_size, SIZE)) * scale,
            width: f32::from(Measure::or(look.pattern_width, WIDTH)) * scale,
            sine,
            cosine,
        })
    }

    pub fn over(&self, x: f32, y: f32, soft: f32, under: Rgb) -> Rgb {
        let across = x * self.cosine + y * self.sine;
        let down = y * self.cosine - x * self.sine;
        let share = self.share(across, down, soft);
        if share <= 0.0 {
            return under;
        }
        mix(under, self.tint.color, self.tint.share * share)
    }

    fn share(&self, x: f32, y: f32, soft: f32) -> f32 {
        let size = self.size;
        let stroke = |far: f32| filled(far - self.width / 2.0, soft);
        match self.pattern {
            Pattern::None => 0.0,
            Pattern::Lines => stroke(near(y, size)),
            Pattern::Grid => stroke(near(x, size).min(near(y, size))),
            Pattern::Dots => filled(near(x, size).hypot(near(y, size)) - self.width, soft),
            Pattern::Waves => {
                let turn = TAU * x / (size * 2.0);
                let slope = (turn.cos() * TAU * 0.11).hypot(1.0);
                stroke(near(y - turn.sin() * size * 0.22, size) / slope)
            }
            Pattern::Zigzag => stroke(near(y - near(x, size * 1.4) * 0.8, size) * 0.78),
            Pattern::Checker => {
                let edge = near(x, size).min(near(y, size));
                let odd = (x / size).floor() + (y / size).floor();
                let inside = odd.rem_euclid(2.0) < 1.0;
                filled(if inside { -edge } else { edge }, soft)
            }
            Pattern::Crosses => {
                let (across, down) = (near(x, size), near(y, size));
                let arm = size * 0.2;
                let bar = |along: f32, off: f32| (along - arm).max(off - self.width / 2.0);
                filled(bar(across, down).min(bar(down, across)), soft)
            }
            Pattern::Rings => stroke((near(x, size).hypot(near(y, size)) - size * 0.36).abs()),
            Pattern::Hexagons => stroke(honeycomb(x / size, y / size) * size),
            Pattern::Triangles => {
                let step = size * SLANT;
                let (left, right) = (x * SLANT - y * 0.5, x * SLANT + y * 0.5);
                stroke(near(y, step).min(near(left, step)).min(near(right, step)))
            }
            Pattern::Bricks => {
                let row = (y / (size * 0.5)).floor();
                let shift = row.rem_euclid(2.0) * size * 0.5;
                stroke(near(y, size * 0.5).min(near(x + shift, size)))
            }
            Pattern::Stars => self.star(x, y, soft),
        }
    }

    fn star(&self, x: f32, y: f32, soft: f32) -> f32 {
        let (column, row) = ((x / self.size).floor(), (y / self.size).floor());
        let place = |value: f32| index(value + 4096.0);
        let dice = |salt: usize| noise(place(column) * 7 + salt, place(row) * 13 + salt);
        let reach = self.width * (0.35 + 0.95 * dice(3) * dice(3));
        let (left, top) = (
            (column + 0.1 + 0.8 * dice(1)) * self.size,
            (row + 0.1 + 0.8 * dice(2)) * self.size,
        );
        filled((x - left).hypot(y - top) - reach, soft) * (0.25 + 0.75 * dice(4))
    }
}

pub fn filled(distance: f32, soft: f32) -> f32 {
    (0.5 - distance / soft.max(0.01)).clamp(0.0, 1.0)
}

fn near(value: f32, step: f32) -> f32 {
    let inside = value.rem_euclid(step);
    inside.min(step - inside)
}

fn honeycomb(x: f32, y: f32) -> f32 {
    let (width, height) = (1.0, SLANT * 2.0);
    let cell = |x: f32, y: f32| {
        (
            x.rem_euclid(width) - width / 2.0,
            y.rem_euclid(height) - height / 2.0,
        )
    };
    let one = cell(x, y);
    let two = cell(x - width / 2.0, y - height / 2.0);
    let (x, y) = if one.0.hypot(one.1) < two.0.hypot(two.1) {
        one
    } else {
        two
    };
    0.5 - (x.abs() * 0.5 + y.abs() * SLANT).max(x.abs())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn distances_repeat_with_the_step() {
        assert!((near(-3.0, 10.0) - 3.0).abs() < 0.001);
        assert!((near(28.0, 10.0) - 2.0).abs() < 0.001);
        assert!(honeycomb(0.5, SLANT).abs() < 0.51);
    }
}
