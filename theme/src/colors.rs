use serde::{Deserialize, Serialize};

use crate::{Color, Ink, Palette, Tone};

pub const DEEPEST: usize = 5;
const READABLE: f32 = 4.5;
const LEGIBLE: f32 = 2.5;
const SUBDUED: u16 = 30;

macro_rules! colors {
    ($($field:ident: $tone:ident = $usual:literal,)*) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
        #[serde(
            default,
            deny_unknown_fields,
            rename_all = "kebab-case",
            bound(deserialize = "T: Deserialize<'de>, Colors<T>: Default")
        )]
        pub struct Colors<T> {
            $(pub $field: T,)*
        }

        impl Default for Colors<Ink> {
            fn default() -> Self {
                Self { $($field: Ink::plain($usual, 100),)* }
            }
        }

        impl<T: Copy> Colors<T> {
            pub fn of(&self, tone: Tone) -> Option<T> {
                match tone {
                    $(Tone::$tone => Some(self.$field),)*
                    Tone::Plain(_) | Tone::Cover => None,
                }
            }
        }

        impl Colors<Ink> {
            pub fn resolved(&self, cover: Color) -> Colors<Color> {
                Colors { $($field: self.settled(Tone::$tone, cover, DEEPEST),)* }
            }

            fn inks(&self) -> impl Iterator<Item = Ink> {
                [$(self.$field,)*].into_iter()
            }
        }
    };
}

colors! {
    window: Window = 0x00_00_00,
    panel: Panel = 0x12_12_12,
    surface: Surface = 0x1f_1f_1f,
    raised: Raised = 0x2a_2a_2a,
    menu: Menu = 0x28_28_28,
    selected: Selected = 0x47_47_47,
    text: Text = 0xff_ff_ff,
    subdued: Subdued = 0xb3_b3_b3,
    track: Track = 0x4d_4d_4d,
    accent: Accent = 0x1e_d7_60,
    on_accent: OnAccent = 0x00_00_00,
}

impl Colors<Ink> {
    fn settled(&self, tone: Tone, cover: Color, depth: usize) -> Color {
        let ink = match tone {
            Tone::Plain(color) => return color,
            Tone::Cover => return cover,
            named if depth == 0 => Self::default().of(named),
            named => self.of(named),
        };
        let below = depth.saturating_sub(1);
        ink.map_or(cover, |ink| {
            let base = self.settled(ink.tone, cover, below);
            ink.mixed(base, |other| self.settled(other, cover, below))
        })
    }

    pub fn is_living(&self) -> bool {
        self.inks()
            .any(|ink| ink.tones().any(|tone| tone == Tone::Cover))
    }

    pub fn palette(&self, cover: Color) -> Palette {
        let mut colors = self.resolved(cover);
        if self.is_living() {
            colors.mend();
        }
        Palette { colors, cover }
    }
}

impl Colors<Color> {
    fn mend(&mut self) {
        let text = self.panel.readable();
        if self.text.contrast(self.panel) < READABLE {
            self.text = text;
        }
        if self.subdued.contrast(self.panel) < LEGIBLE {
            self.subdued = self.panel.over(text, f32::from(SUBDUED) / 100.0);
        }
        if self.on_accent.contrast(self.accent) < LEGIBLE {
            self.on_accent = self.accent.readable();
        }
        for behind in [&mut self.window, &mut self.menu] {
            if self.text.contrast(*behind) < READABLE {
                *behind = self.panel;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Theme, ThemeError};

    #[test]
    fn colors_can_follow_each_other_and_the_cover() -> Result<(), ThemeError> {
        let theme = Theme::parse(
            r##"{"name":"a","colors":{"window":"#200000","panel":"lighter(window, 50)","accent":"cover"}}"##,
        )?;
        let red = theme.palette(Color(0xff_00_00));
        assert_eq!(red.colors.panel, Color(0x90_80_80));
        assert_eq!(red.colors.accent, Color(0xff_00_00));
        assert!(theme.colors.is_living());
        Ok(())
    }

    #[test]
    fn living_colors_stay_readable_with_any_cover() -> Result<(), ThemeError> {
        let theme = Theme::parse(
            r#"{"name":"a","colors":{"panel":"cover","window":"darker(cover, 20)","accent":"cover"}}"#,
        )?;
        for cover in [0, 0x80_80_80, 0xff_ff_ff, 0xff_ff_00, 0x00_00_ff] {
            let colors = theme.palette(Color(cover)).colors;
            assert!(colors.text.contrast(colors.panel) >= READABLE);
            assert!(colors.text.contrast(colors.window) >= READABLE);
            assert!(colors.subdued.contrast(colors.panel) >= LEGIBLE);
            assert!(colors.on_accent.contrast(colors.accent) >= LEGIBLE);
        }
        Ok(())
    }
}
