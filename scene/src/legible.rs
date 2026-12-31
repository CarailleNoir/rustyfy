use rustyfy_theme::Theme;

use crate::canvas::{Rgb, luma};
use crate::math::{index, mix};

const MARGIN: f32 = 1.05;

pub struct Guard {
    linear: [f32; 256],
    darkest: f32,
    brightest: f32,
}

impl Guard {
    pub fn new(theme: &Theme) -> Self {
        let mut linear = [0.0; 256];
        for (level, value) in linear.iter_mut().zip(0_u8..=255) {
            let share = f32::from(value) / 255.0;
            *level = if share <= 0.040_45 {
                share / 12.92
            } else {
                ((share + 0.055) / 1.055).powf(2.4)
            };
        }
        let (mut darkest, mut brightest) = (0.0_f32, 1.0_f32);
        for (color, contrast) in theme.needed_contrasts() {
            let own = color.luminance() + 0.05;
            let contrast = contrast * MARGIN;
            if theme.is_light() {
                darkest = darkest.max(own * contrast - 0.05);
            } else {
                brightest = brightest.min(own / contrast - 0.05);
            }
        }
        Self {
            linear,
            darkest: darkest.min(1.0),
            brightest: brightest.max(0.0),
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
        if light > self.brightest {
            let share = (self.brightest / light).powf(1.0 / 2.2);
            color.map(|channel| channel * share)
        } else if light < self.darkest {
            let missing = (self.darkest - light) / (1.0 - light).max(0.001);
            mix(color, [255.0; 3], missing.powf(1.0 / 1.6).min(1.0))
        } else {
            color
        }
    }
}

#[cfg(test)]
mod tests {
    use rustyfy_theme::Color;

    use super::*;
    use crate::math::byte;

    fn worst(theme: &Theme) -> f32 {
        let guard = Guard::new(theme);
        let mut worst = f32::MAX;
        for red in (0_u8..=255).step_by(51) {
            for green in (0_u8..=255).step_by(51) {
                for blue in (0_u8..=255).step_by(51) {
                    let color = guard.protect([red, green, blue].map(f32::from)).map(byte);
                    worst = worst.min(theme.colors.text.contrast(Color::from(color)));
                }
            }
        }
        worst
    }

    #[test]
    fn text_stays_readable_on_any_glass() {
        let dark = Theme::default();
        assert!(worst(&dark) >= 4.4, "{}", worst(&dark));
        let mut light = Theme::default();
        light.colors.panel = Color(0xff_ff_ff);
        light.colors.text = Color(0x17_17_1a);
        light.colors.subdued = Color(0x5c_5c_66);
        assert!(worst(&light) >= 4.4, "{}", worst(&light));
    }
}
