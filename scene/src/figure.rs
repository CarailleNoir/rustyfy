use rustyfy_theme::{Figure, Measure, Outline, Palette};

use crate::brush::Tint;
use crate::canvas::Rgb;
use crate::math::{ease, index, mix, whole};
use crate::motif::filled;

const WIDTH: u16 = 3;
const SLANT: f32 = 0.866_025_4;

pub struct Shape {
    outline: Outline,
    tint: Tint,
    x: f32,
    y: f32,
    size: f32,
    width: f32,
    blur: f32,
    sine: f32,
    cosine: f32,
}

impl Shape {
    pub fn new(figure: &Figure, palette: &Palette, width: f32, height: f32, scale: f32) -> Self {
        let angle = f32::from(Measure::or(figure.angle, 0));
        let (sine, cosine) = angle.to_radians().sin_cos();
        let share = |value: u16| f32::from(value) / 100.0;
        Self {
            outline: figure.shape,
            tint: Tint::of(figure.color, palette),
            x: share(figure.x.get()) * width,
            y: share(figure.y.get()) * height,
            size: share(figure.size.get()) * width,
            width: f32::from(Measure::or(figure.width, WIDTH)) * scale,
            blur: f32::from(Measure::or(figure.blur, 0)) * scale,
            sine,
            cosine,
        }
    }

    pub fn paint(&self, y: f32, cell: f32, colors: &mut [Rgb]) {
        let reach = self.size * 1.5 + self.width + self.blur + cell;
        if (y - self.y).abs() > reach {
            return;
        }
        let from = index((self.x - reach) / cell);
        let to = index((self.x + reach) / cell + 1.0).min(colors.len());
        for (place, color) in colors.iter_mut().enumerate().take(to).skip(from) {
            let (x, y) = ((whole(place) + 0.5) * cell - self.x, y - self.y);
            let across = x * self.cosine + y * self.sine;
            let down = y * self.cosine - x * self.sine;
            let distance = self.distance(across, down);
            let share = if self.blur > 0.0 {
                ease(filled(distance, self.blur * 2.0 + cell))
            } else {
                filled(distance, cell)
            };
            if share > 0.0 {
                *color = mix(*color, self.tint.color, self.tint.share * share);
            }
        }
    }

    fn distance(&self, x: f32, y: f32) -> f32 {
        let size = self.size;
        let stroke = |far: f32| far.abs() - self.width / 2.0;
        match self.outline {
            Outline::Circle => x.hypot(y) - size,
            Outline::Ring => stroke(x.hypot(y) - size),
            Outline::Square => square(x, y, size),
            Outline::Frame => stroke(square(x, y, size)),
            Outline::Triangle => triangle(x, y, size),
            Outline::Hexagon => {
                let (x, y) = (x.abs(), y.abs());
                (x * SLANT + y * 0.5).max(y) - size * SLANT
            }
            Outline::Star => star(x, y, size),
            Outline::Heart => heart(x / size, -y / size + 0.55) * size,
            Outline::Line => (x - x.clamp(-size, size)).hypot(y) - self.width / 2.0,
            Outline::Moon => {
                let bite = (x - size * 0.48).hypot(y + size * 0.12) - size * 0.86;
                (x.hypot(y) - size).max(-bite)
            }
        }
    }
}

fn square(x: f32, y: f32, size: f32) -> f32 {
    let (x, y) = (x.abs() - size, y.abs() - size);
    x.max(0.0).hypot(y.max(0.0)) + x.max(y).min(0.0)
}

fn triangle(x: f32, y: f32, size: f32) -> f32 {
    let inner = size * 0.5;
    (x.abs() * SLANT - y * 0.5 - inner).max(y - inner)
}

fn star(x: f32, y: f32, size: f32) -> f32 {
    const POINTS: f32 = 5.0;
    let turn = std::f32::consts::TAU / POINTS;
    let angle = x.atan2(-y).rem_euclid(turn);
    let angle = angle.min(turn - angle);
    let far = x.hypot(y);
    let (across, up) = (far * angle.sin(), far * angle.cos());
    let (deep, high) = (0.42 * (turn / 2.0).sin(), 0.42 * (turn / 2.0).cos());
    let (run, rise) = (deep, high - 1.0);
    let length = run.hypot(rise);
    (across * -rise + (up - size) * run) / length
}

fn heart(x: f32, y: f32) -> f32 {
    let x = x.abs();
    if x + y > 1.0 {
        return (x - 0.25).hypot(y - 0.75) - std::f32::consts::SQRT_2 / 4.0;
    }
    let low = x.hypot(y - 1.0);
    let half = (x + y).max(0.0) * 0.5;
    let side = (x - half).hypot(y - half);
    low.min(side).copysign(x - y)
}
