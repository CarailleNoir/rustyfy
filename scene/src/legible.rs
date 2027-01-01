use rustyfy_theme::{Palette, Theme, Zone};

use crate::canvas::{Rgb, luma};
use crate::math::{index, mix, whole};

const MARGIN: f32 = 1.05;
const LEVELS: usize = 1024;
const KNEE: f32 = 0.7;
const DARK_TEXT: f32 = 0.175;

pub struct Guard {
    linear: [f32; 256],
    darkest: f32,
    knee: f32,
    shares: Vec<f32>,
}

impl Guard {
    pub fn new(theme: &Theme, palette: &Palette, zone: Zone) -> Self {
        let mut linear = [0.0; 256];
        for (level, value) in linear.iter_mut().zip(0_u8..=255) {
            *level = brightness(f32::from(value) / 255.0);
        }
        let (mut darkest, mut brightest) = (0.0_f32, 1.0_f32);
        let needed = theme.needed_contrasts(zone, palette);
        let dark = needed
            .first()
            .is_some_and(|(text, _)| text.luminance() < DARK_TEXT);
        for (color, contrast) in needed {
            let own = color.luminance() + 0.05;
            let contrast = contrast * MARGIN;
            if dark {
                darkest = darkest.max(own * contrast - 0.05);
            } else {
                brightest = brightest.min(own / contrast - 0.05);
            }
        }
        Self {
            linear,
            darkest: darkest.min(1.0),
            knee: brightest * KNEE,
            shares: shares(brightest.max(0.001)),
        }
    }

    fn light(&self, color: Rgb) -> f32 {
        luma(color.map(|channel| {
            self.linear
                .get(index(channel))
                .or(self.linear.last())
                .copied()
                .unwrap_or_default()
        }))
    }

    pub fn protect(&self, color: Rgb) -> Rgb {
        let light = self.light(color);
        if light > self.knee {
            let level = index(light * whole(LEVELS - 1));
            let share = self.shares.get(level).copied().unwrap_or(1.0);
            color.map(|channel| channel * share)
        } else if light < self.darkest {
            let missing = (self.darkest - light) / (1.0 - light).max(0.001);
            mix(color, [255.0; 3], missing.powf(1.0 / 1.6).min(1.0))
        } else {
            color
        }
    }
}

fn brightness(share: f32) -> f32 {
    if share <= 0.040_45 {
        share / 12.92
    } else {
        ((share + 0.055) / 1.055).powf(2.4)
    }
}

fn depth(brightness: f32) -> f32 {
    if brightness <= 0.003_130_8 {
        brightness * 12.92
    } else {
        1.055 * brightness.powf(1.0 / 2.4) - 0.055
    }
}

fn shares(brightest: f32) -> Vec<f32> {
    let knee = brightest * KNEE;
    let room = brightest - knee;
    (0..LEVELS)
        .map(|level| {
            let light = whole(level) / whole(LEVELS - 1);
            if brightest >= 1.0 || light <= knee {
                return 1.0;
            }
            let calmed = knee + room * (1.0 - ((knee - light) / room).exp());
            depth(calmed) / depth(light)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use rustyfy_theme::{Color, Ink};

    use super::*;
    use crate::math::byte;

    fn worst(theme: &Theme) -> f32 {
        let palette = theme.still();
        let guard = Guard::new(theme, &palette, Zone::Page);
        let mut worst = f32::MAX;
        for red in (0_u8..=255).step_by(51) {
            for green in (0_u8..=255).step_by(51) {
                for blue in (0_u8..=255).step_by(51) {
                    let color = guard.protect([red, green, blue].map(f32::from)).map(byte);
                    worst = worst.min(palette.colors.text.contrast(Color::from(color)));
                }
            }
        }
        worst
    }

    #[test]
    fn a_brighter_spot_stays_brighter() {
        let theme = Theme::default();
        let guard = Guard::new(&theme, &theme.still(), Zone::Page);
        let lights: Vec<f32> = (0_u8..=255)
            .step_by(15)
            .map(|level| guard.light(guard.protect([f32::from(level); 3])))
            .collect();
        assert!(lights.is_sorted());
    }

    #[test]
    fn text_stays_readable_on_any_glass() {
        let dark = Theme::default();
        assert!(worst(&dark) >= 4.4, "{}", worst(&dark));
        let mut light = Theme::default();
        light.colors.panel = Ink::plain(0xff_ff_ff, 100);
        light.colors.text = Ink::plain(0x17_17_1a, 100);
        light.colors.subdued = Ink::plain(0x5c_5c_66, 100);
        assert!(worst(&light) >= 4.4, "{}", worst(&light));
    }
}
