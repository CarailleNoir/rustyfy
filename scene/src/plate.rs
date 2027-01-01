use rustyfy_theme::{Palette, Plate};

use crate::Area;
use crate::brush::{Brush, Tint};
use crate::canvas::{Canvas, Rgb, saturated};
use crate::legible::Guard;
use crate::math::{ease, index, mix, whole};

const BEND: f32 = 90.0;
const WIDEST_EDGE: f32 = 30.0;
const NARROWEST_EDGE: f32 = 6.0;
const PRISM: [f32; 3] = [1.0, 0.93, 0.86];
const SUN: (f32, f32) = (-0.5, -0.866);
const RIM: f32 = 1.6;
const GLOW: f32 = 0.22;
const WHITE: Rgb = [255.0; 3];
const CLEAR: f32 = 3.0;

pub struct Glass {
    pub blur: f32,
    pub saturation: u16,
    brush: Brush,
    area: Area,
    centre: (f32, f32),
    half: (f32, f32),
    radius: f32,
    edge: f32,
    bend: f32,
    shine: f32,
    rim: f32,
    border: f32,
    border_tint: Tint,
    shadow: f32,
    shadow_tint: Tint,
    guard: Guard,
    clear: bool,
}

pub struct Behind<'a> {
    pub canvas: &'a Canvas,
    pub cell: f32,
    pub sharp: Option<&'a [Rgb]>,
}

struct Spot {
    inside: f32,
    normal: (f32, f32),
}

impl Glass {
    pub fn new(plate: &Plate, palette: &Palette, area: Area, scale: f32, guard: Guard) -> Self {
        let area = Area {
            x: (area.x * scale).round(),
            y: (area.y * scale).round(),
            width: (area.width * scale).round(),
            height: (area.height * scale).round(),
        };
        let half = (area.width / 2.0, area.height / 2.0);
        let radius = (f32::from(plate.radius) * scale).min(half.0).min(half.1);
        Self {
            blur: f32::from(plate.blur) * scale,
            saturation: plate.saturation,
            brush: Brush::new(
                plate.fill.as_slice(),
                palette,
                plate.angle,
                area.width,
                area.height,
            ),
            area,
            centre: (area.x + half.0, area.y + half.1),
            half,
            radius,
            edge: (WIDEST_EDGE * scale).min(radius.max(NARROWEST_EDGE * scale)),
            bend: f32::from(plate.refraction) / 100.0 * BEND * scale,
            shine: f32::from(plate.shine) / 100.0,
            rim: RIM * scale,
            border: f32::from(plate.border) * scale,
            border_tint: Tint::of(plate.border_fill, palette),
            shadow: f32::from(plate.shadow) * scale,
            shadow_tint: Tint::of(plate.shadow_fill, palette),
            guard,
            clear: f32::from(plate.blur) < CLEAR,
        }
    }

    fn spot(&self, x: f32, y: f32) -> Spot {
        let (left, top) = (x - self.centre.0, y - self.centre.1);
        let across = left.abs() - self.half.0 + self.radius;
        let down = top.abs() - self.half.1 + self.radius;
        let (beyond, below) = (across.max(0.0), down.max(0.0));
        let corner = beyond.hypot(below);
        let distance = corner + across.max(down).min(0.0) - self.radius;
        let normal = if corner > 0.0 {
            (beyond / corner, below / corner)
        } else if across > down {
            (1.0, 0.0)
        } else {
            (0.0, 1.0)
        };
        Spot {
            inside: -distance,
            normal: (normal.0.copysign(left), normal.1.copysign(top)),
        }
    }

    pub fn shade(&self, y: f32, colors: &mut [Rgb]) {
        if self.shadow <= 0.0 || self.shadow_tint.share <= 0.0 {
            return;
        }
        let drop = self.shadow / 4.0;
        let (top, bottom) = (self.area.y, self.area.y + self.area.height);
        if y < top - self.shadow || y > bottom + self.shadow + drop {
            return;
        }
        let from = index(self.area.x - self.shadow);
        let to = index(self.area.x + self.area.width + self.shadow).min(colors.len());
        for (x, color) in colors.iter_mut().enumerate().take(to).skip(from) {
            let spot = self.spot(whole(x) + 0.5, y - drop);
            let far = -spot.inside / self.shadow;
            if far < 1.0 {
                let share = ease((1.0 - far) / 1.5);
                *color = mix(
                    *color,
                    self.shadow_tint.color,
                    self.shadow_tint.share * share,
                );
            }
        }
    }

    pub fn paint(&self, y: f32, colors: &mut [Rgb], behind: &Behind<'_>) {
        if y < self.area.y || y > self.area.y + self.area.height {
            return;
        }
        let from = index(self.area.x);
        let to = index(self.area.x + self.area.width).min(colors.len());
        for (x, color) in colors.iter_mut().enumerate().take(to).skip(from) {
            let sharp = behind.sharp.and_then(|sharp| sharp.get(x).copied());
            let x = whole(x) + 0.5;
            let spot = self.spot(x, y);
            let covered = (spot.inside + 0.5).clamp(0.0, 1.0);
            if covered <= 0.0 {
                continue;
            }
            let near = 1.0 - (spot.inside / self.edge).clamp(0.0, 1.0);
            let seen = match sharp.filter(|_| self.clear && (near <= 0.0 || self.bend <= 0.0)) {
                Some(color) => saturated(color, self.saturation),
                None => self.seen(x, y, near, &spot, behind),
            };
            let tint = self.brush.at(x - self.area.x, y - self.area.y);
            let glass = self.polished(self.guard.protect(tint.over(seen)), near, &spot);
            *color = mix(*color, glass, covered);
        }
    }

    fn seen(&self, x: f32, y: f32, near: f32, spot: &Spot, behind: &Behind<'_>) -> Rgb {
        let (behind, cell) = (behind.canvas, behind.cell);
        if near <= 0.0 || self.bend <= 0.0 {
            return behind.sample(x / cell, y / cell);
        }
        let push = self.bend * (1.0 - (1.0 - near * near).max(0.0).sqrt());
        let through = |share: f32| {
            behind.sample(
                (x - spot.normal.0 * push * share) / cell,
                (y - spot.normal.1 * push * share) / cell,
            )
        };
        let [red, green, blue] = PRISM.map(through);
        [red[0], green[1], blue[2]]
    }

    fn polished(&self, color: Rgb, near: f32, spot: &Spot) -> Rgb {
        let mut color = color;
        if self.shine > 0.0 && near > 0.0 {
            let facing = spot.normal.0.mul_add(SUN.0, spot.normal.1 * SUN.1);
            let lit = if facing > 0.0 { facing } else { -facing * 0.7 };
            let glow = near * near * near * GLOW * (0.35 + 0.65 * lit);
            let line = (1.0 - spot.inside / self.rim).clamp(0.0, 1.0);
            let share = glow + line * (0.18 + 0.72 * lit * lit);
            color = mix(color, WHITE, (share * self.shine).min(1.0));
        }
        if self.border > 0.0 {
            let share = (self.border - spot.inside + 0.5).clamp(0.0, 1.0);
            color = mix(
                color,
                self.border_tint.color,
                self.border_tint.share * share,
            );
        }
        color
    }
}
