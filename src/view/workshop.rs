use std::rc::Rc;

use rustyfy_theme::{Color, Colors, Edge, Layout, Shape, Side, Text, Theme};
use slint::{ComponentHandle, Global, Image, Model, ModelRc, VecModel};

use super::View;
use super::history::Place;
use crate::background;
use crate::covers::Pixels;
use crate::github;
use crate::host::{self, WebPanel};
use crate::pictures;
use crate::themes::{self, Wardrobe};
use crate::ui::{
    AppWindow, CatalogueState, Dial, Swatch, Theme as Dress, ThemeCard, ThemeShelf,
    Workshop as WorkshopView,
};

struct Shade {
    label: &'static str,
    detail: &'static str,
    part: fn(&mut Colors) -> &mut Color,
}

struct Span {
    label: &'static str,
    detail: &'static str,
    range: (u8, u8),
    read: fn(Shape) -> u8,
    write: fn(&mut Shape, u8),
}

macro_rules! span {
    ($label:literal, $detail:literal, $field:ident, $least:literal, $most:literal) => {
        Span {
            label: $label,
            detail: $detail,
            range: ($least, $most),
            read: |shape| shape.$field.get(),
            write: |shape, value| shape.$field = rustyfy_theme::Measure::new(value),
        }
    };
}

const SHADES: [Shade; 11] = [
    Shade {
        label: "Couleur principale",
        detail: "Boutons lecture, éléments actifs",
        part: |colors| &mut colors.accent,
    },
    Shade {
        label: "Icône sur la couleur principale",
        detail: "Le triangle dans le bouton lecture",
        part: |colors| &mut colors.on_accent,
    },
    Shade {
        label: "Fenêtre",
        detail: "Tout au fond, derrière les panneaux",
        part: |colors| &mut colors.window,
    },
    Shade {
        label: "Panneaux",
        detail: "Bibliothèque, page, côté droit",
        part: |colors| &mut colors.panel,
    },
    Shade {
        label: "Surfaces",
        detail: "Recherche, boutons, haut de l'accueil",
        part: |colors| &mut colors.surface,
    },
    Shade {
        label: "Surfaces au survol",
        detail: "Quand la souris passe dessus",
        part: |colors| &mut colors.raised,
    },
    Shade {
        label: "Menus et fenêtres",
        detail: "Clic droit, boîtes de dialogue",
        part: |colors| &mut colors.menu,
    },
    Shade {
        label: "Sélection",
        detail: "La playlist ouverte, dans la bibliothèque",
        part: |colors| &mut colors.selected,
    },
    Shade {
        label: "Texte",
        detail: "Titres et boutons",
        part: |colors| &mut colors.text,
    },
    Shade {
        label: "Texte secondaire",
        detail: "Artistes, durées, détails",
        part: |colors| &mut colors.subdued,
    },
    Shade {
        label: "Barres vides",
        detail: "Volume et progression",
        part: |colors| &mut colors.track,
    },
];

const SPANS: [Span; 6] = [
    span!("Arrondi des panneaux", "", panels, 0, 24),
    span!("Arrondi des pochettes", "", covers, 0, 24),
    span!("Arrondi des boutons", "", buttons, 0, 24),
    span!("Espace entre les panneaux", "", gap, 0, 24),
    span!("Hauteur des lignes", "", rows, 48, 72),
    span!("Taille des pochettes", "", cards, 120, 200),
];

pub struct Workshop {
    wardrobe: Wardrobe,
    draft: Option<Theme>,
    fetched: bool,
    swatches: Rc<VecModel<Swatch>>,
    dials: Rc<VecModel<Dial>>,
}

impl Workshop {
    pub fn new(wardrobe: Wardrobe) -> Self {
        Self {
            wardrobe,
            draft: None,
            fetched: false,
            swatches: Rc::default(),
            dials: Rc::default(),
        }
    }

    fn theme(&self, from: ThemeShelf, index: i32) -> Option<&Theme> {
        let themes = match from {
            ThemeShelf::Official => &self.wardrobe.official,
            ThemeShelf::Community => &self.wardrobe.community,
            ThemeShelf::Mine => &self.wardrobe.mine,
        };
        themes.get(usize::try_from(index).ok()?)
    }
}

impl View {
    pub(super) fn prepare_workshop(&mut self) {
        let view = WorkshopView::get(&self.window);
        view.set_swatches(ModelRc::from(Rc::clone(&self.workshop.swatches)));
        view.set_dials(ModelRc::from(Rc::clone(&self.workshop.dials)));
        view.set_wallpapers_available(host::PICTURES_AVAILABLE && self.store.is_some());
        view.set_veil(f32::from(self.settings.veil) / 100.0);
        Dress::get(&self.window).set_veil(f32::from(self.settings.veil) / 100.0);
        dress(&self.window, &self.settings.theme);
        self.show_themes();
        if self.settings.wallpaper
            && let Some(store) = self.store.clone()
        {
            background(
                move || pictures::load(&store.wallpaper()),
                |view, picture| view.hang_wallpaper(picture),
            );
        }
    }

    fn show_themes(&self) {
        let view = WorkshopView::get(&self.window);
        let worn = &self.settings.theme;
        let cards = |themes: &[Theme]| {
            let cards: VecModel<ThemeCard> = themes.iter().map(|theme| card(theme, worn)).collect();
            ModelRc::new(cards)
        };
        let wardrobe = &self.workshop.wardrobe;
        view.set_official(cards(&wardrobe.official));
        view.set_community(cards(&wardrobe.community));
        view.set_mine(cards(&wardrobe.mine));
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
            let shown = WorkshopView::get(&view.window);
            if let Some(catalogue) = catalogue {
                view.workshop.wardrobe.welcome(catalogue);
                view.show_themes();
                shown.set_catalogue(CatalogueState::Loaded);
            } else {
                view.workshop.fetched = false;
                shown.set_catalogue(CatalogueState::Failed);
            }
        });
    }

    pub(super) fn wear_theme(&mut self, from: ThemeShelf, index: i32) {
        if let Some(theme) = self.workshop.theme(from, index).cloned() {
            self.workshop.draft = None;
            self.wear(theme);
        }
    }

    fn wear(&mut self, theme: Theme) {
        dress(&self.window, &theme);
        self.settings.theme = theme;
        self.settings.save();
        self.show_themes();
    }

    pub(super) fn delete_theme(&mut self, index: i32) {
        if let Ok(index) = usize::try_from(index) {
            self.workshop.wardrobe.discard(index);
            self.show_themes();
        }
    }

    pub(super) fn new_theme(&mut self) {
        if self.workshop.draft.is_none() {
            let mut theme = self.settings.theme.clone();
            theme.name = Text::cleaned("Mon thème");
            theme.description = Text::default();
            self.sign(&mut theme);
            self.workshop.draft = Some(theme);
        }
        self.open_editor();
    }

    pub(super) fn modify_theme(&mut self, from: ThemeShelf, index: i32) {
        let Some(mut theme) = self.workshop.theme(from, index).cloned() else {
            return;
        };
        if from != ThemeShelf::Mine {
            theme.name = Text::cleaned(&format!("{} perso", theme.name.as_str()));
            theme.description = Text::default();
            self.sign(&mut theme);
        }
        self.workshop.draft = Some(theme);
        self.open_editor();
    }

    fn sign(&self, theme: &mut Theme) {
        theme.author = Text::cleaned(&self.settings.pseudonym);
    }

    fn open_editor(&mut self) {
        let Some(draft) = &self.workshop.draft else {
            return;
        };
        let view = WorkshopView::get(&self.window);
        view.set_name(draft.name.as_str().into());
        view.set_author(draft.author.as_str().into());
        view.set_description(draft.description.as_str().into());
        view.set_font(draft.font.as_str().into());
        self.workshop.swatches.set_vec(swatches(&draft.colors));
        self.workshop.dials.set_vec(dials(draft.shape));
        self.show_draft();
        self.go(Place::Editor);
    }

    fn show_draft(&self) {
        let Some(draft) = &self.workshop.draft else {
            return;
        };
        dress(&self.window, draft);
        let view = WorkshopView::get(&self.window);
        view.set_library_right(draft.layout.library == Side::Right);
        view.set_player_top(draft.layout.player == Edge::Top);
        view.set_gradients(draft.layout.gradients);
        let warning = draft.legibility().err();
        view.set_warning(
            warning
                .map(|warning| format!("Attention, {warning}"))
                .unwrap_or_default()
                .into(),
        );
    }

    pub(super) fn set_swatch(&mut self, index: i32, shade: slint::Color) {
        self.paint(
            index,
            Color::from([shade.red(), shade.green(), shade.blue()]),
        );
    }

    pub(super) fn set_swatch_code(&mut self, index: i32, code: &str) {
        if let Some(color) = Color::parse(code.trim()) {
            self.paint(index, color);
        }
    }

    fn paint(&mut self, index: i32, color: Color) {
        let (Some(draft), Ok(index)) = (&mut self.workshop.draft, usize::try_from(index)) else {
            return;
        };
        let Some(shade) = SHADES.get(index) else {
            return;
        };
        *(shade.part)(&mut draft.colors) = color;
        self.workshop
            .swatches
            .set_row_data(index, swatch(shade, color));
        self.show_draft();
    }

    pub(super) fn set_dial(&mut self, index: i32, value: i32) {
        let (Some(draft), Ok(index), Ok(value)) = (
            &mut self.workshop.draft,
            usize::try_from(index),
            u8::try_from(value),
        ) else {
            return;
        };
        let Some(span) = SPANS.get(index) else {
            return;
        };
        (span.write)(&mut draft.shape, value);
        self.workshop
            .dials
            .set_row_data(index, dial(span, draft.shape));
        self.show_draft();
    }

    pub(super) fn set_theme_text(&mut self, [name, author, description, font]: [&str; 4]) {
        let Some(draft) = &mut self.workshop.draft else {
            return;
        };
        draft.name = Text::cleaned(name);
        draft.author = Text::cleaned(author);
        draft.description = Text::cleaned(description);
        draft.font = Text::cleaned(font);
        self.show_draft();
    }

    pub(super) fn set_theme_layout(&mut self, right: bool, top: bool, gradients: bool) {
        let Some(draft) = &mut self.workshop.draft else {
            return;
        };
        draft.layout = Layout {
            library: if right { Side::Right } else { Side::Left },
            player: if top { Edge::Top } else { Edge::Bottom },
            gradients,
        };
        self.show_draft();
    }

    pub(super) fn leave_editor(&mut self) {
        self.workshop.draft = None;
        dress(&self.window, &self.settings.theme);
        if self.history.current() == &Place::Editor {
            self.go_back();
        }
    }

    fn keep_draft(&mut self) -> Option<Theme> {
        let theme = self.workshop.draft.clone()?;
        if theme.slug().is_empty() {
            self.notify("Donne un nom à ton thème");
            return None;
        }
        if self.workshop.wardrobe.is_official(&theme) {
            self.notify("Un thème officiel porte déjà ce nom");
            return None;
        }
        if let Err(error) = self.workshop.wardrobe.keep(theme.clone()) {
            self.notify(&format!("Impossible d’enregistrer : {error}"));
            return None;
        }
        theme
            .author
            .as_str()
            .clone_into(&mut self.settings.pseudonym);
        self.wear(theme.clone());
        Some(theme)
    }

    pub(super) fn save_theme(&mut self) {
        if self.keep_draft().is_some() {
            self.workshop.draft = None;
            WorkshopView::get(&self.window).set_shelf(ThemeShelf::Mine);
            self.notify("Thème enregistré");
            self.open_themes();
        }
    }

    pub(super) fn publish_theme(&mut self) {
        let Some(theme) = self.keep_draft() else {
            return;
        };
        if let Err(error) = theme.review() {
            self.notify(&format!("Pas encore publiable : {error}"));
            return;
        }
        if !WebPanel::AVAILABLE {
            self.copy_theme();
            return;
        }
        self.open_site(
            "Publier mon thème",
            github::new_theme(&themes::file_name(&theme), &theme.to_json()),
        );
    }

    pub(super) fn copy_theme(&mut self) {
        let copied = self
            .workshop
            .draft
            .as_ref()
            .is_some_and(|draft| host::copy(&draft.to_json()));
        self.notify(if copied {
            "Thème copié, tu peux l’envoyer à quelqu’un"
        } else {
            "Impossible de copier le thème"
        });
    }

    pub(super) fn paste_theme(&mut self) {
        match host::pasted().map(|text| Theme::parse(&text)) {
            Some(Ok(theme)) => {
                self.workshop.draft = Some(theme);
                self.open_editor();
            }
            Some(Err(error)) => self.notify(&error.to_string()),
            None => self.notify("Rien à coller"),
        }
    }

    pub(super) fn choose_wallpaper(&mut self) {
        let (Some(store), Some(handle)) = (self.store.clone(), self.handle) else {
            return;
        };
        background(
            move || {
                let source = host::pick_picture(handle)?;
                Some(pictures::keep_wallpaper(&source, &store.wallpaper()))
            },
            |view, chosen| match chosen {
                Some(Some(picture)) => {
                    view.settings.wallpaper = true;
                    view.settings.save();
                    view.hang_wallpaper(Some(picture));
                }
                Some(None) => view.notify("Cette image est illisible"),
                None => {}
            },
        );
    }

    fn hang_wallpaper(&self, picture: Option<Pixels>) {
        let picture = picture.map(Image::from_rgba8).unwrap_or_default();
        Dress::get(&self.window).set_wallpaper(picture);
    }

    pub(super) fn remove_wallpaper(&mut self) {
        self.settings.wallpaper = false;
        self.settings.save();
        self.hang_wallpaper(None);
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

fn swatches(colors: &Colors) -> Vec<Swatch> {
    let mut colors = *colors;
    SHADES
        .iter()
        .map(|shade| swatch(shade, *(shade.part)(&mut colors)))
        .collect()
}

fn swatch(shade: &Shade, color: Color) -> Swatch {
    Swatch {
        label: shade.label.into(),
        detail: shade.detail.into(),
        shade: tone(color),
        code: color.to_string().into(),
    }
}

fn dials(shape: Shape) -> Vec<Dial> {
    SPANS.iter().map(|span| dial(span, shape)).collect()
}

fn dial(span: &Span, shape: Shape) -> Dial {
    let (least, most) = span.range;
    Dial {
        label: span.label.into(),
        detail: span.detail.into(),
        value: (span.read)(shape).into(),
        least: least.into(),
        most: most.into(),
    }
}

fn card(theme: &Theme, worn: &Theme) -> ThemeCard {
    let colors = &theme.colors;
    ThemeCard {
        name: theme.name.as_str().into(),
        author: theme.author.as_str().into(),
        description: theme.description.as_str().into(),
        window: tone(colors.window),
        panel: tone(colors.panel),
        surface: tone(colors.surface),
        raised: tone(colors.raised),
        text: tone(colors.text),
        subdued: tone(colors.subdued),
        accent: tone(colors.accent),
        panel_radius: theme.shape.panels.get().into(),
        cover_radius: theme.shape.covers.get().into(),
        library_right: theme.layout.library == Side::Right,
        player_top: theme.layout.player == Edge::Top,
        active: theme == worn,
    }
}

fn dress(window: &AppWindow, theme: &Theme) {
    let view = Dress::get(window);
    let (colors, shape) = (&theme.colors, &theme.shape);
    view.set_window(tone(colors.window));
    view.set_panel(tone(colors.panel));
    view.set_surface(tone(colors.surface));
    view.set_raised(tone(colors.raised));
    view.set_menu(tone(colors.menu));
    view.set_selected(tone(colors.selected));
    view.set_text(tone(colors.text));
    view.set_subdued(tone(colors.subdued));
    view.set_track(tone(colors.track));
    view.set_accent(tone(colors.accent));
    view.set_on_accent(tone(colors.on_accent));
    view.set_light(theme.is_light());
    view.set_panel_radius(shape.panels.get().into());
    view.set_cover_radius(shape.covers.get().into());
    view.set_button_radius(shape.buttons.get().into());
    view.set_gap(shape.gap.get().into());
    view.set_row(shape.rows.get().into());
    view.set_card(shape.cards.get().into());
    view.set_library_right(theme.layout.library == Side::Right);
    view.set_player_top(theme.layout.player == Edge::Top);
    view.set_gradients(theme.layout.gradients);
    view.set_chosen_font(theme.font.as_str().trim().into());
    window.window().request_redraw();
}

fn tone(color: Color) -> slint::Color {
    let [red, green, blue] = color.channels();
    slint::Color::from_rgb_u8(red, green, blue)
}
