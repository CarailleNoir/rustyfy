use crate::{Color, Ink, Inks, Palette, Part, Source, Spread, Theme, ThemeError, Zone};

const READABLE: f32 = 4.5;
const LEGIBLE: f32 = 2.5;
const SOLID: f32 = 0.6;
const HIGH_EDGE: f32 = 0.04;
const LOW_EDGE: f32 = 0.95;
const NEUTRAL: Color = Color(0x53_53_53);

impl Theme {
    pub fn still(&self) -> Palette {
        let colors = self.colors.palette(NEUTRAL).colors;
        Palette {
            colors,
            cover: colors.panel,
        }
    }

    pub fn review(&self) -> Result<(), ThemeError> {
        if self.author.is_empty() {
            return Err(ThemeError::Anonymous);
        }
        self.legibility()
    }

    pub fn legibility(&self) -> Result<(), ThemeError> {
        let palette = self.still();
        let colors = &palette.colors;
        let pairs = [
            ("texte sur panneau", colors.text, colors.panel, READABLE),
            ("texte sur fenêtre", colors.text, colors.window, READABLE),
            ("texte sur menu", colors.text, colors.menu, READABLE),
            (
                "texte secondaire sur panneau",
                colors.subdued,
                colors.panel,
                LEGIBLE,
            ),
            (
                "icône sur couleur principale",
                colors.on_accent,
                colors.accent,
                LEGIBLE,
            ),
        ];
        pairs
            .into_iter()
            .find(|(_, front, back, least)| front.contrast(*back) < *least)
            .map_or(Ok(()), |(place, ..)| Err(ThemeError::Unreadable(place)))?;
        self.zones_legibility(&palette)?;
        self.edges_legibility(&palette)?;
        self.parts_legibility(&palette)
    }

    fn zones_legibility(&self, palette: &Palette) -> Result<(), ThemeError> {
        let zones = [
            (Zone::Menu, "texte sur les menus"),
            (Zone::Library, "texte sur la bibliothèque"),
            (Zone::Side, "texte sur le panneau de droite"),
            (Zone::Page, "texte sur la page"),
            (Zone::Top, "texte sur la barre du haut"),
            (Zone::Player, "texte sur la barre de lecture"),
        ];
        for (zone, place) in zones {
            let text = palette.paint(self.tones(zone).text);
            let own = text != palette.colors.text;
            let fill = self.plate(zone).fill;
            let bare = self.is_bare(zone);
            let behind = if bare {
                palette.colors.window
            } else {
                palette.colors.panel
            };
            let hidden = |ink: Ink| {
                let color = palette.paint(ink).over(behind, ink.opacity());
                (ink.opacity() >= SOLID || own) && text.contrast(color) < LEGIBLE
            };
            if (own || zone == Zone::Menu) && fill.iter().any(hidden) {
                return Err(ThemeError::Unreadable(place));
            }
        }
        Ok(())
    }

    fn edges_legibility(&self, palette: &Palette) -> Result<(), ThemeError> {
        let backdrop = &self.backdrop;
        let plain = backdrop.source == Source::Colors && backdrop.gradient == Spread::Linear;
        if !plain || backdrop.dim.get() != 0 {
            return Ok(());
        }
        let edges = [
            (Zone::Top, HIGH_EDGE, "texte sur le décor, barre du haut"),
            (Zone::Player, LOW_EDGE, "texte sur le décor, lecteur"),
        ];
        for (zone, height, place) in edges {
            let text = palette.paint(self.tones(zone).text);
            let faint = [0.0, 0.5, 1.0].into_iter().any(|across| {
                let behind = self.backdrop_color(palette, across, height);
                text.contrast(behind) < LEGIBLE
            });
            if self.is_bare(zone) && faint {
                return Err(ThemeError::Unreadable(place));
            }
        }
        Ok(())
    }

    fn backdrop_color(&self, palette: &Palette, across: f32, down: f32) -> Color {
        let window = palette.colors.window;
        let shade = |ink: Ink| palette.paint(ink).over(window, ink.opacity());
        let inks: Vec<Color> = self.backdrop.fill.iter().map(shade).collect();
        let (sine, cosine) = f32::from(self.backdrop.angle.get()).to_radians().sin_cos();
        let way = (across - 0.5) * sine - (down - 0.5) * cosine;
        let place = (0.5 + way / (sine.abs() + cosine.abs())).clamp(0.0, 1.0);
        let last = inks.len().saturating_sub(1);
        let mut step = 0;
        let mut rest = place * f32::from(u16::try_from(last).unwrap_or_default());
        while rest > 1.0 && step + 1 < last {
            rest -= 1.0;
            step += 1;
        }
        match (inks.get(step), inks.get(step + 1)) {
            (Some(near), Some(far)) => far.over(*near, rest.min(1.0)),
            (Some(only), None) => *only,
            _ => window,
        }
    }

    fn parts_legibility(&self, palette: &Palette) -> Result<(), ThemeError> {
        let parts = [
            (Part::Bubbles, "texte sur les bulles"),
            (Part::Chips, "texte sur les filtres"),
            (Part::Buttons, "texte sur les boutons"),
            (Part::Cards, "texte sur les cartes"),
            (Part::Tiles, "texte sur les raccourcis"),
            (Part::Songs, "texte sur les lignes"),
            (Part::Fields, "texte sur les champs"),
        ];
        let usual = palette.paint(self.tones(Zone::Page).text);
        let panel = palette.colors.panel;
        for (part, place) in parts {
            let finish = self.finish(part);
            let clashes = |inks: &Inks, text: Option<Ink>| {
                let own = text.is_some();
                let text = text.map_or(usual, |text| palette.paint(text));
                inks.iter().any(|ink| {
                    let share = ink.opacity();
                    let color = palette.paint(ink).over(panel, share);
                    (share >= SOLID || own) && text.contrast(color) < LEGIBLE
                })
            };
            if clashes(&finish.fill, finish.text)
                || clashes(&finish.hover, finish.text_hover)
                || (finish.text_active.is_some() && clashes(&finish.active, finish.text_active))
            {
                return Err(ThemeError::Unreadable(place));
            }
        }
        Ok(())
    }

    pub fn needed_contrasts(&self, zone: Zone, palette: &Palette) -> [(Color, f32); 2] {
        let tones = self.tones(zone);
        [
            (palette.paint(tones.text), READABLE),
            (palette.paint(tones.subdued), LEGIBLE),
        ]
    }

    pub fn is_light(&self) -> bool {
        let colors = self.still().colors;
        colors.panel.luminance() > colors.text.luminance()
    }
}
