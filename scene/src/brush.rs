use rustyfy_theme::{Ink, Palette};

use crate::canvas::Rgb;
use crate::math::{index, mix, whole};

#[derive(Clone, Copy)]
pub struct Tint {
    pub color: Rgb,
    pub share: f32,
}

pub struct Brush {
    tints: Vec<Tint>,
    across: f32,
    down: f32,
    start: f32,
}

impl Tint {
    pub fn of(ink: Ink, palette: &Palette) -> Self {
        Self {
            color: palette.color(ink.tone).channels().map(f32::from),
            share: ink.opacity(),
        }
    }

    fn toward(self, other: Self, share: f32) -> Self {
        Self {
            color: mix(self.color, other.color, share),
            share: self.share + (other.share - self.share) * share,
        }
    }

    pub fn over(self, under: Rgb) -> Rgb {
        mix(under, self.color, self.share)
    }
}

impl Brush {
    pub fn new(inks: &[Ink], palette: &Palette, angle: u16, width: f32, height: f32) -> Self {
        let (sine, cosine) = f32::from(angle).to_radians().sin_cos();
        let (across, down) = (sine, -cosine);
        let length = (width * across.abs() + height * down.abs()).max(1.0);
        Self {
            tints: inks.iter().map(|ink| Tint::of(*ink, palette)).collect(),
            across: across / length,
            down: down / length,
            start: 0.5 - (width * across + height * down) / (2.0 * length),
        }
    }

    pub fn at(&self, x: f32, y: f32) -> Tint {
        let clear = Tint {
            color: [0.0; 3],
            share: 0.0,
        };
        let steps = self.tints.len().saturating_sub(1);
        if steps == 0 {
            return self.tints.first().copied().unwrap_or(clear);
        }
        let place = (self.start + x * self.across + y * self.down).clamp(0.0, 1.0) * whole(steps);
        let step = index(place).min(steps - 1);
        match (self.tints.get(step), self.tints.get(step + 1)) {
            (Some(from), Some(to)) => from.toward(*to, place - whole(step)),
            _ => clear,
        }
    }
}

#[cfg(test)]
mod tests {
    use rustyfy_theme::{Color, Theme};

    use super::*;

    #[test]
    fn a_gradient_goes_from_the_first_to_the_last_colour() {
        let palette = Theme::default().palette(Color(0));
        let inks = [Ink::plain(0, 100), Ink::plain(0xff_ff_ff, 100)];
        let down = Brush::new(&inks, &palette, 180, 100.0, 50.0);
        assert!(down.at(50.0, 0.0).color[0] < 1.0);
        assert!(down.at(50.0, 50.0).color[0] > 254.0);
        let right = Brush::new(&inks, &palette, 90, 100.0, 50.0);
        assert!(right.at(0.0, 25.0).color[0] < 1.0);
        assert!((right.at(50.0, 0.0).color[0] - 127.5).abs() < 1.0);
    }
}
