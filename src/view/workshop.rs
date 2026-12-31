use std::hash::{BuildHasher, RandomState};
use std::rc::Rc;

use rustyfy_theme::{
    Backdrop, Color, Colors, Edge, Ink, Inks, Layout, Light, Measure, Side, Source, Text, Theme,
    Tone, Zone,
};
use slint::{Global, Image, Model, ModelRc, Timer, VecModel};

use super::bench::Bench;
use super::costume::tone;
use super::history::Place;
use super::{Undo, View};
use crate::background;
use crate::github;
use crate::host::{self, WebPanel};
use crate::pictures;
use crate::themes::{self, Wardrobe};
use crate::ui::{
    CatalogueState, Dial, Swatch, Theme as Dress, ThemeCard, ThemeShelf, Workshop as WorkshopView,
};
use crate::words;

const GLASS: i32 = 1;
const DARK: i32 = 2;
const LIGHT: i32 = 3;

struct Shade {
    label: &'static str,
    detail: &'static str,
    part: fn(&mut Colors) -> &mut Color,
}

struct Span {
    label: &'static str,
    detail: &'static str,
    unit: &'static str,
    range: (u16, u16),
    read: fn(&Theme) -> u16,
    write: fn(&mut Theme, u16),
}

macro_rules! span {
    ($label:literal, $detail:literal, $unit:literal, $least:literal, $most:literal, $($field:ident).+) => {
        Span {
            label: $label,
            detail: $detail,
            unit: $unit,
            range: ($least, $most),
            read: |theme| theme.$($field).+.get(),
            write: |theme, value| theme.$($field).+ = Measure::new(value),
        }
    };
}

macro_rules! glass {
    ($label:literal, $detail:literal, $unit:literal, $most:literal, $field:ident) => {
        Span {
            label: $label,
            detail: $detail,
            unit: $unit,
            range: (0, $most),
            read: |theme| theme.plate(Zone::Page).$field,
            write: |theme, value| theme.zones.all.$field = Some(Measure::new(value)),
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

const SPANS: [Span; 9] = [
    span!("Arrondi des panneaux", "", "px", 0, 40, shape.panels),
    span!("Arrondi des pochettes", "", "px", 0, 40, shape.covers),
    span!("Arrondi des boutons", "", "px", 0, 24, shape.buttons),
    span!("Espace entre les panneaux", "", "px", 0, 32, shape.gap),
    span!("Hauteur des lignes", "", "px", 48, 72, shape.rows),
    span!("Taille des pochettes", "", "px", 120, 200, shape.cards),
    span!(
        "Barre de lecture détachée",
        "Elle flotte au-dessus du bord",
        "px",
        0,
        40,
        layout.player_margin
    ),
    span!(
        "Largeur de la barre de lecture",
        "",
        "%",
        50,
        100,
        layout.player_width
    ),
    span!("Épaisseur des titres", "", "", 400, 900, text.title_weight),
];

const PANES: [Span; 9] = [
    Span {
        label: "Transparence",
        detail: "On voit le décor à travers les panneaux",
        unit: "%",
        range: (0, 100),
        read: |theme| {
            let strongest = theme
                .plate(Zone::Page)
                .fill
                .iter()
                .map(|ink| ink.strength)
                .max();
            100 - u16::from(strongest.unwrap_or(100).min(100))
        },
        write: |theme, value| {
            let strength = u8::try_from(100 - value.min(100)).unwrap_or(100);
            let mut fill = theme.plate(Zone::Page).fill;
            fill.set_strength(strength);
            theme.zones.all.fill = Some(fill);
        },
    },
    glass!("Flou du verre", "", "px", 80, blur),
    glass!(
        "Couleurs derrière le verre",
        "100 = normales",
        "%",
        250,
        saturation
    ),
    glass!("Effet loupe sur les bords", "", "%", 100, refraction),
    glass!("Reflet du contour", "", "%", 100, shine),
    glass!("Ombre", "", "px", 60, shadow),
    span!(
        "Flou de la pochette",
        "Pour le décor « Pochette »",
        "",
        0,
        100,
        backdrop.blur
    ),
    span!("Assombrir le décor", "", "%", 0, 100, backdrop.dim),
    span!("Grain", "", "%", 0, 100, backdrop.grain),
];

pub struct Workshop {
    wardrobe: Wardrobe,
    pub(super) draft: Option<Theme>,
    edited: Option<String>,
    pub(super) bench: Bench,
    pub(super) dusk: Timer,
    fetched: bool,
    swatches: Rc<VecModel<Swatch>>,
    dials: Rc<VecModel<Dial>>,
    panes: Rc<VecModel<Dial>>,
}

impl Workshop {
    pub fn new(wardrobe: Wardrobe) -> Self {
        Self {
            wardrobe,
            draft: None,
            edited: None,
            dusk: Timer::default(),
            bench: Bench::default(),
            fetched: false,
            swatches: Rc::default(),
            dials: Rc::default(),
            panes: Rc::default(),
        }
    }

    pub(super) fn theme(&self, from: ThemeShelf, index: i32) -> Option<&Theme> {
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
        view.set_glass_dials(ModelRc::from(Rc::clone(&self.workshop.panes)));
        view.set_wallpapers_available(host::PICTURES_AVAILABLE && self.store.is_some());
        view.set_veil(f32::from(self.settings.veil) / 100.0);
        Dress::get(&self.window).set_veil(f32::from(self.settings.veil) / 100.0);
        self.follow_nights();
        self.dress(&self.worn().clone());
        self.show_themes();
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
        let worn = &self.worn().clone();
        let night = self.settings.night.clone();
        let stage = &mut self.stage;
        let sought = words::fold(view.get_words().trim());
        let family = view.get_family();
        let mut cards = |themes: &[Theme]| {
            let cards: VecModel<ThemeCard> = (0..)
                .zip(themes)
                .filter(|(_, theme)| belongs(theme, family) && is_named(theme, &sought))
                .map(|(place, theme)| ThemeCard {
                    place,
                    nightly: night.as_ref() == Some(theme),
                    ..card(theme, worn, stage.tile(theme))
                })
                .collect();
            ModelRc::new(cards)
        };
        let wardrobe = &self.workshop.wardrobe;
        view.set_official(cards(&wardrobe.official));
        view.set_community(cards(&wardrobe.community));
        view.set_mine(cards(&wardrobe.mine));
        let total = wardrobe.official.len();
        view.set_total(i32::try_from(total).unwrap_or(i32::MAX));
    }

    pub(super) fn put_themes_away(&mut self) {
        let view = WorkshopView::get(&self.window);
        view.set_official(ModelRc::default());
        view.set_community(ModelRc::default());
        view.set_mine(ModelRc::default());
        self.stage.forget_tiles();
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
            let name = self.official_themes()[index].name.as_str().to_owned();
            self.wear_official(index);
            self.notify(&format!("Thème « {name} »"));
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
        if let Some(theme) = self.workshop.theme(from, index).cloned() {
            self.close_bench();
            self.workshop.draft = None;
            self.wear(theme);
        }
    }

    pub(super) fn delete_theme(&mut self, index: i32) {
        if let Ok(index) = usize::try_from(index) {
            let Some(theme) = self.workshop.wardrobe.discard(index) else {
                return;
            };
            self.show_themes();
            let message = format!("« {} » est supprimé", theme.name.as_str());
            self.offer_undo(&message, Undo::Theme(Box::new(theme)));
        }
    }

    pub(super) fn bring_back(&mut self, theme: Theme) {
        if self.workshop.wardrobe.is_mine(&theme.slug())
            || self.workshop.wardrobe.keep(theme).is_err()
        {
            self.notify("Impossible de remettre ce thème");
        }
        self.show_themes();
    }

    pub(super) fn new_theme(&mut self) {
        if self.workshop.draft.is_none() {
            let mut theme = self.worn().clone();
            theme.name = Text::cleaned(&self.workshop.wardrobe.free_name("Mon thème"));
            theme.description = Text::default();
            self.sign(&mut theme);
            self.workshop.draft = Some(theme);
            self.workshop.edited = None;
        }
        self.open_editor();
    }

    pub(super) fn modify_theme(&mut self, from: ThemeShelf, index: i32) {
        let Some(mut theme) = self.workshop.theme(from, index).cloned() else {
            return;
        };
        if from != ThemeShelf::Mine {
            let name = format!("{} perso", theme.name.as_str());
            theme.name = Text::cleaned(&self.workshop.wardrobe.free_name(&name));
            theme.description = Text::default();
            self.sign(&mut theme);
        }
        self.workshop.edited = (from == ThemeShelf::Mine).then(|| theme.slug());
        self.close_bench();
        self.workshop.draft = Some(theme);
        self.open_editor();
    }

    pub(super) fn sign(&self, theme: &mut Theme) {
        theme.author = Text::cleaned(&self.settings.pseudonym);
    }

    pub(super) fn try_theme(&mut self, theme: Theme) {
        self.workshop.draft = Some(theme);
        self.workshop.edited = None;
        self.open_editor();
    }

    fn open_editor(&mut self) {
        self.refresh_editor();
        self.go(Place::Editor);
    }

    pub(super) fn refresh_editor(&mut self) {
        let Some(draft) = &self.workshop.draft else {
            return;
        };
        let view = WorkshopView::get(&self.window);
        view.set_name(draft.name.as_str().into());
        view.set_author(draft.author.as_str().into());
        view.set_description(draft.description.as_str().into());
        view.set_font(draft.font.as_str().into());
        self.workshop.swatches.set_vec(swatches(&draft.colors));
        self.workshop.dials.set_vec(dials(&SPANS, draft));
        self.workshop.panes.set_vec(dials(&PANES, draft));
        self.show_draft();
    }

    fn show_draft(&mut self) {
        let Some(draft) = self.workshop.draft.clone() else {
            return;
        };
        self.dress(&draft);
        self.follow_draft();
        let view = WorkshopView::get(&self.window);
        view.set_library_right(draft.layout.library == Side::Right);
        view.set_player_top(draft.layout.player == Edge::Top);
        view.set_gradients(draft.layout.gradients);
        view.set_backdrop(match &draft.backdrop {
            backdrop if backdrop.source == Source::Cover => 2,
            backdrop if backdrop.is_empty() => 0,
            _ => 1,
        });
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
        let model = Rc::clone(&self.workshop.dials);
        self.turn(&SPANS, &model, index, value);
    }

    pub(super) fn set_glass_dial(&mut self, index: i32, value: i32) {
        let model = Rc::clone(&self.workshop.panes);
        self.turn(&PANES, &model, index, value);
    }

    fn turn(&mut self, spans: &[Span], model: &VecModel<Dial>, index: i32, value: i32) {
        let (Some(draft), Ok(index), Ok(value)) = (
            &mut self.workshop.draft,
            usize::try_from(index),
            u16::try_from(value),
        ) else {
            return;
        };
        let Some(span) = spans.get(index) else {
            return;
        };
        (span.write)(draft, value);
        model.set_row_data(index, dial(span, draft));
        self.show_draft();
    }

    pub(super) fn set_backdrop(&mut self, choice: i32) {
        let Some(draft) = &mut self.workshop.draft else {
            return;
        };
        draft.backdrop = match choice {
            1 => lights(),
            2 => Backdrop {
                source: Source::Cover,
                dim: Measure::new(30),
                ..lights()
            },
            _ => Backdrop::default(),
        };
        if choice != 0 && draft.zones.is_empty() {
            let all = &mut draft.zones.all;
            all.fill = Some(Inks::one(Tone::Panel, 45));
            all.blur = Some(Measure::new(24));
            all.shine = Some(Measure::new(40));
        }
        self.refresh_editor();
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
            ..draft.layout
        };
        self.show_draft();
    }

    pub(super) fn leave_editor(&mut self) {
        self.close_bench();
        self.workshop.draft = None;
        self.dress(&self.worn().clone());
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
        let slug = theme.slug();
        if self.workshop.edited.as_ref() != Some(&slug) && self.workshop.wardrobe.is_mine(&slug) {
            self.notify("Tu as déjà un thème à ce nom, choisis-en un autre");
            return None;
        }
        if let Err(error) = self.workshop.wardrobe.keep(theme.clone()) {
            self.notify(&format!("Impossible d’enregistrer : {error}"));
            return None;
        }
        self.workshop.edited = Some(slug);
        theme
            .author
            .as_str()
            .clone_into(&mut self.settings.pseudonym);
        self.wear(theme.clone());
        Some(theme)
    }

    pub(super) fn save_theme(&mut self) {
        if self.keep_draft().is_some() {
            self.close_bench();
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
        let (file, json) = (themes::file_name(&theme), theme.to_json());
        let address = github::new_theme(&file, &json).unwrap_or_else(|| {
            host::copy(&json);
            self.notify("Ton thème est copié : colle-le dans la page GitHub");
            github::empty_theme(&file)
        });
        self.open_site("Publier mon thème", address);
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
                self.close_bench();
                self.try_theme(theme);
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
        GLASS => theme.is_scenic(),
        DARK => !theme.is_light(),
        LIGHT => theme.is_light(),
        _ => true,
    }
}

fn is_named(theme: &Theme, sought: &str) -> bool {
    let (name, author, about) = (&theme.name, &theme.author, &theme.description);
    let text = format!("{} {} {}", name.as_str(), author.as_str(), about.as_str());
    sought.is_empty() || words::contains(&text, sought)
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

fn dials(spans: &[Span], theme: &Theme) -> Vec<Dial> {
    spans.iter().map(|span| dial(span, theme)).collect()
}

fn dial(span: &Span, theme: &Theme) -> Dial {
    let (least, most) = span.range;
    Dial {
        label: span.label.into(),
        detail: span.detail.into(),
        value: (span.read)(theme).into(),
        least: least.into(),
        most: most.into(),
        unit: span.unit.into(),
    }
}

fn lights() -> Backdrop {
    let light = |tone, strength, x, y, size| Light {
        color: Ink::new(tone, strength),
        x: Measure::new(x),
        y: Measure::new(y),
        size: Measure::new(size),
    };
    Backdrop {
        lights: vec![
            light(Tone::Accent, 55, 10, 5, 60),
            light(Tone::Cover, 55, 90, 90, 65),
        ],
        ..Backdrop::default()
    }
}

fn card(theme: &Theme, worn: &Theme, scene: Image) -> ThemeCard {
    let colors = &theme.colors;
    ThemeCard {
        place: 0,
        nightly: false,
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
        scene,
        active: theme == worn,
    }
}
