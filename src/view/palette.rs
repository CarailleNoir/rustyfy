use slint::{Global, Image, ModelRc, SharedString, VecModel};

use super::View;
use super::history::Place;
use crate::catalog::Query;
use crate::covers::CoverSize;
use crate::host;
use crate::player::Command;
use crate::spotify::{ItemKind, Song};
use crate::ui::{EntryRow, Palette, PaletteKind, PaletteRow, SongSource};
use crate::words;

const MOST: usize = 9;
const MOST_SONGS: usize = 4;
const MOST_THEMES: usize = 3;

const EQUALIZER: &str = "Égaliseur";

type Act = fn(&mut View);

struct Order {
    title: &'static str,
    hint: &'static str,
    act: Act,
}

#[derive(Clone)]
pub enum Choice {
    Act(Act),
    Open(String),
    Play(Box<Song>),
    Wear(usize),
    Search(String),
}

const ORDERS: [Order; 24] = [
    Order {
        title: "Lecture ou pause",
        hint: "Espace",
        act: |view| view.order(Command::Toggle),
    },
    Order {
        title: "Titre suivant",
        hint: "Ctrl + →",
        act: |view| view.order(Command::Next),
    },
    Order {
        title: "Titre précédent",
        hint: "Ctrl + ←",
        act: |view| view.order(Command::Previous),
    },
    Order {
        title: "Lecture aléatoire",
        hint: "Ctrl + S",
        act: |view| view.order(Command::ToggleShuffle),
    },
    Order {
        title: "Répéter",
        hint: "Ctrl + R",
        act: |view| view.order(Command::CycleRepeat),
    },
    Order {
        title: "Paroles",
        hint: "Ctrl + P",
        act: |view| view.go(Place::Lyrics),
    },
    Order {
        title: "Plein écran avec les paroles",
        hint: "F11",
        act: |view| view.toggle_immersive(),
    },
    Order {
        title: "Mini-lecteur",
        hint: "Ctrl + M",
        act: |view| view.toggle_mini(),
    },
    Order {
        title: "Accueil",
        hint: "",
        act: |view| view.go(Place::Home),
    },
    Order {
        title: "Tes écoutes",
        hint: "",
        act: |view| view.go(Place::Listening),
    },
    Order {
        title: EQUALIZER,
        hint: "Ctrl + E",
        act: |view| view.go(Place::Equalizer),
    },
    Order {
        title: "Changer de thème",
        hint: "",
        act: View::open_themes,
    },
    Order {
        title: "Thème au hasard",
        hint: "",
        act: View::surprise_theme,
    },
    Order {
        title: "Créer un thème",
        hint: "",
        act: View::new_theme,
    },
    Order {
        title: "Guide des thèmes",
        hint: "",
        act: View::open_guide,
    },
    Order {
        title: "Créer une playlist",
        hint: "Ctrl + N",
        act: |view| view.create_playlist(Vec::new()),
    },
    Order {
        title: "Arrêter la musique dans 30 minutes",
        hint: "",
        act: |view| view.sleep_after(30),
    },
    Order {
        title: "Arrêter à la fin du titre",
        hint: "",
        act: |view| view.sleep_after(-1),
    },
    Order {
        title: "Annuler la minuterie",
        hint: "",
        act: |view| view.sleep_after(0),
    },
    Order {
        title: "Titres et artistes bloqués",
        hint: "",
        act: |view| view.go(Place::Blocked),
    },
    Order {
        title: "Paramètres",
        hint: "Ctrl + ,",
        act: |view| view.go(Place::Settings),
    },
    Order {
        title: "Raccourcis clavier",
        hint: "",
        act: |view| view.go(Place::Shortcuts),
    },
    Order {
        title: "Discord",
        hint: "",
        act: |view| view.go(Place::Discord),
    },
    Order {
        title: "Compte",
        hint: "",
        act: |view| view.go(Place::Account),
    },
];

impl View {
    pub(super) fn open_palette(&mut self) {
        self.search_palette("");
        Palette::get(&self.window).set_hint("Une playlist, un titre, un réglage, un thème…".into());
        self.behind_glass(|window| Palette::get(window).set_open(true));
    }

    pub(super) fn close_palette(&mut self) {
        Palette::get(&self.window).set_open(false);
        self.choices.clear();
    }

    pub(super) fn search_palette(&mut self, text: &str) {
        let folded = words::fold(text.trim());
        let mut found: Vec<(Choice, PaletteRow)> = Vec::new();
        let orders = ORDERS
            .iter()
            .filter(|order| host::EQUALIZER || order.title != EQUALIZER)
            .filter(|order| words::contains(order.title, &folded));
        if folded.is_empty() {
            found.extend(orders.take(MOST).map(offer));
        } else {
            self.match_library(&folded, &mut found);
            found.extend(orders.map(offer));
            self.match_songs(&folded, &mut found);
            self.match_themes(&folded, &mut found);
            found.truncate(MOST - 1);
            let place = found.len().min(2);
            let search = PaletteRow {
                kind: PaletteKind::Search,
                title: format!("Chercher « {} »", text.trim()).into(),
                detail: "Sur Spotify".into(),
                ..PaletteRow::default()
            };
            found.insert(place, (Choice::Search(text.trim().to_owned()), search));
        }
        self.lay_choices(found);
    }

    pub(super) fn find_places(&mut self, song: &str) {
        let playlists: Vec<String> = self
            .library
            .iter()
            .filter(|item| ItemKind::of(&item.uri) == ItemKind::Playlist && self.owns(&item.uri))
            .map(|item| item.uri.clone())
            .collect();
        if playlists.is_empty() {
            self.notify("Tu n’as pas encore de playlist à toi");
            return;
        }
        self.notify("Je cherche dans tes playlists…");
        self.sought = Some(song.to_owned());
        self.ask(Query::Whereabouts {
            song: song.to_owned(),
            playlists,
        });
    }

    pub(super) fn show_places(&mut self, song: &str, holders: &[String]) {
        let title = self.song(song).map(|song| song.name).unwrap_or_default();
        if holders.is_empty() {
            self.notify(&format!("« {title} » n’est dans aucune de tes playlists"));
            return;
        }
        let items: Vec<_> = self
            .library
            .iter()
            .filter(|item| holders.contains(&item.uri))
            .map(|item| self.library_row(item))
            .collect();
        let mut found = Vec::new();
        self.offer_places(items, &mut found);
        self.lay_choices(found);
        let palette = Palette::get(&self.window);
        palette.set_hint(format!("« {title} » est dans").into());
        self.behind_glass(|window| Palette::get(window).set_open(true));
    }

    fn lay_choices(&mut self, found: Vec<(Choice, PaletteRow)>) {
        let (choices, rows): (Vec<_>, Vec<_>) = found.into_iter().unzip();
        self.choices = choices;
        let palette = Palette::get(&self.window);
        palette.set_rows(ModelRc::new(VecModel::from(rows)));
        palette.set_chosen(0);
    }

    fn match_library(&mut self, folded: &str, found: &mut Vec<(Choice, PaletteRow)>) {
        let places: Vec<_> = self
            .library
            .iter()
            .filter(|item| words::contains(&item.name, folded))
            .take(MOST_SONGS)
            .map(|item| self.library_row(item))
            .collect();
        self.offer_places(places, found);
    }

    fn offer_places(
        &mut self,
        places: Vec<(EntryRow, Option<String>)>,
        found: &mut Vec<(Choice, PaletteRow)>,
    ) {
        for (row, cover) in places {
            let shown = PaletteRow {
                kind: PaletteKind::Place,
                title: row.title,
                detail: row.subtitle,
                hint: SharedString::default(),
                cover: self.gallery.image(cover.as_deref(), CoverSize::Row),
                round: ItemKind::of(&row.uri) == ItemKind::Artist,
            };
            found.push((Choice::Open(row.uri.into()), shown));
        }
    }

    fn match_songs(&mut self, folded: &str, found: &mut Vec<(Choice, PaletteRow)>) {
        let songs: Vec<_> = self
            .page_songs
            .visible()
            .filter(|song| {
                words::contains(&format!("{} {}", song.name, song.artists.join(" ")), folded)
            })
            .take(MOST_SONGS)
            .cloned()
            .collect();
        for song in songs {
            let shown = PaletteRow {
                kind: PaletteKind::Song,
                title: song.name.as_str().into(),
                detail: song.artists.join(", ").into(),
                cover: self.gallery.image(song.cover.as_deref(), CoverSize::Row),
                ..PaletteRow::default()
            };
            found.push((Choice::Play(Box::new(song)), shown));
        }
    }

    fn match_themes(&self, folded: &str, found: &mut Vec<(Choice, PaletteRow)>) {
        let themes = self.official_themes().iter().enumerate();
        let named = themes
            .filter(|(_, theme)| words::contains(&format!("theme {}", theme.name.as_str()), folded))
            .take(MOST_THEMES);
        found.extend(named.map(|(index, theme)| {
            let shown = PaletteRow {
                kind: PaletteKind::Theme,
                title: theme.name.as_str().into(),
                detail: "Thème".into(),
                ..PaletteRow::default()
            };
            (Choice::Wear(index), shown)
        }));
    }

    fn play_found(&mut self, song: Song) {
        let row = self
            .page_songs
            .visible()
            .position(|shown| shown.uri == song.uri);
        match row {
            Some(row) => self.play_song(SongSource::Page, row),
            None => self.play_alone(song),
        }
    }

    pub(super) fn run_palette(&mut self, row: i32) {
        let choice = usize::try_from(row)
            .ok()
            .and_then(|row| self.choices.get(row))
            .cloned();
        self.close_palette();
        match choice {
            Some(Choice::Act(act)) => act(self),
            Some(Choice::Open(uri)) => self.open(&uri),
            Some(Choice::Play(song)) => self.play_found(*song),
            Some(Choice::Wear(index)) => self.wear_official(index),
            Some(Choice::Search(text)) => self.go(Place::Search(text)),
            None => {}
        }
    }
}

fn offer(order: &Order) -> (Choice, PaletteRow) {
    let shown = PaletteRow {
        kind: PaletteKind::Action,
        title: order.title.into(),
        hint: order.hint.into(),
        cover: Image::default(),
        ..PaletteRow::default()
    };
    (Choice::Act(order.act), shown)
}
