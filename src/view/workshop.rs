use std::hash::{BuildHasher, RandomState};
use std::ops::Range;
use std::rc::Rc;

use rustyfy_theme::{Case, Edge, Header, Palette, Part, Side, Sleeve, Text, Theme, Tone, Zone};
use slint::{Brush, Global, Image, Model, ModelRc, Timer, VecModel};

use super::bench::Bench;
use super::brushes::{brush, shade, tone};
use super::desk::Desk;
use super::history::Place;
use super::studio::Draft;
use super::{Undo, View};
use crate::background;
use crate::host;
use crate::pictures;
use crate::themes::{self, Wardrobe};
use crate::ui::{CatalogueState, Theme as Dress, ThemeCard, ThemeShelf, Workshop as WorkshopView};
use crate::words;

const SCENIC: i32 = 1;
const DARK: i32 = 2;
const LIGHT: i32 = 3;
const LIVING: i32 = 4;
const GREY: i32 = 8;
const HUES: [(u16, u16); 7] = [
    (345, 15),
    (15, 45),
    (45, 70),
    (70, 165),
    (165, 250),
    (250, 290),
    (290, 345),
];

pub struct Workshop {
    pub(super) wardrobe: Wardrobe,
    pub(super) draft: Option<Draft>,
    pub(super) bench: Bench,
    pub(super) dusk: Timer,
    pub(super) fitting: Timer,
    pub(super) desk: Desk,
    fetched: bool,
    seen: Range<i32>,
    cards: Rc<VecModel<ThemeCard>>,
}

impl Workshop {
    pub fn new(wardrobe: Wardrobe) -> Self {
        Self {
            wardrobe,
            draft: None,
            dusk: Timer::default(),
            fitting: Timer::default(),
            desk: Desk::default(),
            bench: Bench::default(),
            fetched: false,
            seen: 0..0,
            cards: Rc::default(),
        }
    }

    pub(super) fn theme(&self, from: ThemeShelf, index: i32) -> Option<&Theme> {
        self.themes(from).get(usize::try_from(index).ok()?)
    }

    fn themes(&self, from: ThemeShelf) -> &[Theme] {
        match from {
            ThemeShelf::Official => &self.wardrobe.official,
            ThemeShelf::Community => &self.wardrobe.community,
            ThemeShelf::Mine => &self.wardrobe.mine,
        }
    }

    fn whereabouts(&self, theme: &Theme) -> Option<(ThemeShelf, i32)> {
        [
            ThemeShelf::Mine,
            ThemeShelf::Official,
            ThemeShelf::Community,
        ]
        .into_iter()
        .find_map(|shelf| {
            let place = self.themes(shelf).iter().position(|known| known == theme)?;
            Some((shelf, i32::try_from(place).ok()?))
        })
    }
}

impl View {
    pub(super) fn prepare_workshop(&mut self) {
        let view = WorkshopView::get(&self.window);
        view.set_shown(ModelRc::from(Rc::clone(&self.workshop.cards)));
        view.set_wallpapers_available(self.store.is_some());
        view.set_veil(f32::from(self.settings.veil) / 100.0);
        Dress::get(&self.window).set_veil(f32::from(self.settings.veil) / 100.0);
        self.follow_nights();
        self.dress(&self.worn().clone());
        if self.settings.wallpaper
            && let Some(store) = self.store.clone()
        {
            background(move || pictures::load(&store.wallpaper()), Self::decorate);
        }
    }

    pub(super) fn show_themes(&mut self) {
        if self.history.current() != &Place::Themes {
            return;
        }
        let view = WorkshopView::get(&self.window);
        let worn = self.worn().clone();
        let night = self.settings.night.as_ref();
        let sought = words::fold(view.get_words().trim());
        let (wall, family, hue) = (view.get_shelf(), view.get_family(), view.get_hue());
        let tint = self.stage.tint();
        let cards: Vec<ThemeCard> = (0..)
            .zip(self.workshop.themes(wall))
            .filter(|(_, theme)| {
                belongs(theme, family) && is_colored(theme, hue) && is_named(theme, &sought)
            })
            .map(|(place, theme)| ThemeCard {
                shelf: wall,
                place,
                nightly: night == Some(theme),
                active: *theme == worn,
                ..card(theme, &theme.palette(tint))
            })
            .collect();
        let count = |themes: &[Theme]| i32::try_from(themes.len()).unwrap_or(i32::MAX);
        let wardrobe = &self.workshop.wardrobe;
        view.set_officials(count(&wardrobe.official));
        view.set_communals(count(&wardrobe.community));
        view.set_owned(count(&wardrobe.mine));
        let (origin, place) = self
            .workshop
            .whereabouts(&worn)
            .unwrap_or((ThemeShelf::Official, -1));
        view.set_worn(ThemeCard {
            shelf: origin,
            place,
            active: true,
            nightly: night == Some(&worn),
            scene: self.stage.tile(&worn),
            ..card(&worn, &worn.palette(tint))
        });
        self.workshop.cards.set_vec(cards);
        self.paint_tiles();
    }

    pub(super) fn show_tiles(&mut self, first: i32, count: i32) {
        self.workshop.seen = first..first.saturating_add(count);
        self.paint_tiles();
    }

    fn paint_tiles(&self) {
        let seen = &self.workshop.seen;
        let cards = Rc::clone(&self.workshop.cards);
        for (row, index) in (0..cards.row_count()).zip(0..) {
            let Some(mut card) = cards.row_data(row).filter(|card| card.scenic) else {
                continue;
            };
            let painted = card.scene.size().width > 0;
            if painted == seen.contains(&index) {
                continue;
            }
            card.scene = self
                .workshop
                .theme(card.shelf, card.place)
                .filter(|_| !painted)
                .map_or_else(Image::default, |theme| self.stage.tile(theme));
            cards.set_row_data(row, card);
        }
    }

    pub(super) fn put_themes_away(&mut self) {
        self.workshop.cards.clear();
        WorkshopView::get(&self.window).set_worn(ThemeCard::default());
    }

    pub(super) fn official_themes(&self) -> &[Theme] {
        &self.workshop.wardrobe.official
    }

    pub(super) fn wear_official(&mut self, index: usize) {
        if let Ok(index) = i32::try_from(index) {
            self.wear_theme(ThemeShelf::Official, index);
        }
    }

    pub(super) fn surprise_theme(&mut self) {
        let worn = self.worn();
        let others: Vec<usize> = (0..)
            .zip(self.official_themes())
            .filter(|(_, theme)| *theme != worn)
            .map(|(index, _)| index)
            .collect();
        let drawn = usize::try_from(RandomState::new().hash_one(()) >> 1).unwrap_or_default();
        if let Some(&index) = others.get(drawn % others.len().max(1)) {
            self.wear_official(index);
        }
    }

    pub(super) fn open_themes(&mut self) {
        self.go(Place::Themes);
        if self.settings.catalogue && !self.workshop.fetched {
            self.fetch_catalogue();
        }
    }

    pub(super) fn fetch_catalogue(&mut self) {
        self.workshop.fetched = true;
        WorkshopView::get(&self.window).set_catalogue(CatalogueState::Loading);
        background(themes::fetch, |view, catalogue| {
            let state = if let Some(catalogue) = catalogue {
                view.workshop.wardrobe.welcome(catalogue);
                view.show_themes();
                CatalogueState::Loaded
            } else {
                view.workshop.fetched = false;
                CatalogueState::Failed
            };
            WorkshopView::get(&view.window).set_catalogue(state);
        });
    }

    pub(super) fn wear_theme(&mut self, from: ThemeShelf, index: i32) {
        let Some(theme) = self.workshop.theme(from, index).cloned() else {
            return;
        };
        let before = self.worn().clone();
        if before == theme && self.stage.wears(&theme) {
            return;
        }
        self.close_bench();
        self.workshop.draft = None;
        let message = format!("Tu portes « {} »", theme.name.as_str());
        self.wear(theme);
        self.offer_undo(&message, Undo::Wear(Box::new(before)));
    }

    pub(super) fn delete_theme(&mut self, index: i32) {
        let Ok(index) = usize::try_from(index) else {
            return;
        };
        let source = self
            .workshop
            .wardrobe
            .mine
            .get(index)
            .map(|theme| self.workshop.wardrobe.source(theme));
        let (Some(theme), Some(source)) = (self.workshop.wardrobe.discard(index), source) else {
            return;
        };
        self.show_themes();
        let message = format!("« {} » est supprimé", theme.name.as_str());
        self.offer_undo(&message, Undo::Theme(Box::new(theme), source));
    }

    pub(super) fn bring_back(&mut self, theme: Theme, source: &str) {
        if self.workshop.wardrobe.is_mine(&theme.slug())
            || self.workshop.wardrobe.keep(theme, source).is_err()
        {
            self.notify("Impossible de remettre ce thème");
        }
        self.show_themes();
    }

    pub(super) fn named(&self, wanted: &str) -> String {
        let mut name = self.workshop.wardrobe.free_name(wanted);
        if Text::<32>::cleaned(&name).as_str() != name {
            name = self.workshop.wardrobe.free_name("Mon thème");
        }
        name
    }

    pub(super) fn choose_wallpaper(&mut self) {
        let Some(store) = self.store.clone() else {
            return;
        };
        let handle = self.handle;
        background(
            move || {
                let source = host::pick_picture(handle)?;
                Some(pictures::keep_wallpaper(&source, &store.wallpaper()))
            },
            |view, chosen| match chosen {
                Some(Some(picture)) => {
                    view.settings.wallpaper = true;
                    view.settings.save();
                    view.decorate(Some(picture));
                }
                Some(None) => view.notify("Cette image est illisible"),
                None => {}
            },
        );
    }

    pub(super) fn remove_wallpaper(&mut self) {
        self.settings.wallpaper = false;
        self.settings.save();
        self.decorate(None);
        if let Some(store) = &self.store {
            let _ = std::fs::remove_file(store.wallpaper());
        }
    }

    pub(super) fn save_veil(&mut self) {
        let veil = WorkshopView::get(&self.window).get_veil();
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let percent = (veil.clamp(0.0, 1.0) * 100.0).round() as u8;
        self.settings.veil = percent;
        self.settings.save();
        Dress::get(&self.window).set_veil(veil);
    }
}

fn belongs(theme: &Theme, family: i32) -> bool {
    match family {
        SCENIC => theme.is_scenic(),
        DARK => !theme.is_light(),
        LIGHT => theme.is_light(),
        LIVING => theme.follows_cover(),
        _ => true,
    }
}

fn is_colored(theme: &Theme, wanted: i32) -> bool {
    if wanted == 0 {
        return true;
    }
    let hue = theme.still().colors.accent.hue();
    let (Some(hue), false) = (hue, wanted == GREY) else {
        return hue.is_none() && wanted == GREY;
    };
    let range = usize::try_from(wanted - 1)
        .ok()
        .and_then(|index| HUES.get(index));
    range.is_some_and(|&(from, to)| {
        if from > to {
            hue >= from || hue < to
        } else {
            (from..to).contains(&hue)
        }
    })
}

fn is_named(theme: &Theme, sought: &str) -> bool {
    let (name, author, about) = (&theme.name, &theme.author, &theme.description);
    let text = format!("{} {} {}", name.as_str(), author.as_str(), about.as_str());
    sought.is_empty() || words::contains(&text, sought)
}

fn card(theme: &Theme, palette: &Palette) -> ThemeCard {
    let (colors, shape, layout) = (&palette.colors, &theme.shape, &theme.layout);
    let paint = |part: Part, active: bool| {
        let finish = theme.finish(part);
        let inks = if active { &finish.active } else { &finish.fill };
        brush(inks, palette, finish.angle, 0)
    };
    let text = |zone: Zone| shade(theme.tones(zone).text, palette);
    let bar = theme.bars.fill.as_ref();
    ThemeCard {
        name: theme.name.as_str().into(),
        author: theme.author.as_str().into(),
        description: theme.description.as_str().into(),
        window: tone(colors.window),
        panel: tone(colors.panel),
        surface: tone(colors.surface),
        raised: tone(colors.raised),
        text: text(Zone::Page),
        subdued: shade(theme.tones(Zone::Page).subdued, palette),
        accent: tone(colors.accent),
        on_accent: tone(colors.on_accent),
        library_text: text(Zone::Library),
        player_text: text(Zone::Player),
        play: paint(Part::Play, false),
        chip: paint(Part::Chips, true),
        tile: paint(Part::Tiles, false),
        bar: bar.map_or_else(
            || Brush::SolidColor(text(Zone::Player)),
            |bar| brush(bar, palette, 90, 0),
        ),
        rail: theme.bars.rail.map_or_else(
            || tone(palette.color(Tone::Track)),
            |rail| shade(rail, palette),
        ),
        panel_radius: theme.plate(Zone::Page).radius.into(),
        cover_radius: shape.covers.get().into(),
        button_radius: shape.buttons.get().into(),
        gap: shape.gap.get().into(),
        margin: layout.player_margin.get().into(),
        spread: f32::from(layout.player_width.get()) / 100.0,
        round_covers: shape.cover_style != Sleeve::Square,
        library_right: layout.library == Side::Right,
        player_top: layout.player == Edge::Top,
        header_center: layout.header == Header::Center,
        font: first_font(theme).into(),
        title_weight: theme.text.title_weight.get().into(),
        title_case: match theme.text.title_case {
            Case::Normal => 0,
            Case::Upper => 1,
            Case::Lower => 2,
        },
        title_italic: theme.text.title_italic,
        scenic: theme.is_scenic(),
        living: theme.follows_cover(),
        ..ThemeCard::default()
    }
}

fn first_font(theme: &Theme) -> &str {
    let (title, body) = (theme.text.title_font.as_str(), theme.font.as_str());
    if title.trim().is_empty() { body } else { title }.trim()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn painted(accent: &str) -> Theme {
        let text = format!(r#"{{ "name": "Essai", "colors": {{ "accent": "{accent}" }} }}"#);
        Theme::parse(&text).unwrap_or_default()
    }

    #[test]
    fn themes_are_sorted_by_hue() {
        for (accent, hue) in [
            ("#ff2020", 1),
            ("#ff8a20", 2),
            ("#20d060", 4),
            ("#2080ff", 5),
            ("#808080", GREY),
        ] {
            let theme = painted(accent);
            let found: Vec<i32> = (1..=GREY).filter(|hue| is_colored(&theme, *hue)).collect();
            assert_eq!(found, [hue], "{accent}");
            assert!(is_colored(&theme, 0));
        }
    }
}
