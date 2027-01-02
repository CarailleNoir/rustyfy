use slint::{ComponentHandle, Global, ModelRc};

use super::View;
use super::history::Place;
use crate::catalog::{Page, Query};
use crate::spotify::{Entity, ItemKind, is_liked_songs};
use crate::ui::{
    EntryRow, Header, Lyrics, Page as PageView, PageKind, Results, SearchFilter, Session,
};

impl View {
    pub(super) fn go_back(&mut self) {
        if self.history.back() {
            self.arrive();
        }
    }

    pub(super) fn go_forward(&mut self) {
        if self.history.forward() {
            self.arrive();
        }
    }
    pub(super) fn open(&mut self, uri: &str) {
        let release = self
            .page
            .iter()
            .flat_map(|open| &open.page.albums)
            .any(|release| release.uri == uri && release.is_short());
        if release {
            self.ask(Query::Release(uri.to_owned()));
            return;
        }
        match ItemKind::of(uri) {
            ItemKind::Playlist | ItemKind::Album | ItemKind::Artist | ItemKind::Show => {
                self.go(Place::Entity(uri.to_owned()));
            }
            ItemKind::Track => {
                let known = self.song(uri);
                if let Some(song) = known {
                    self.play_alone(song);
                }
            }
            ItemKind::Other => {}
        }
    }

    pub(super) fn go(&mut self, place: Place) {
        if self.history.visit(place) || self.failed {
            self.arrive();
        }
    }

    pub(super) fn arrive(&mut self) {
        self.sought = None;
        self.hunted = None;
        let session = Session::get(&self.window);
        session.set_can_go_back(self.history.can_go_back());
        session.set_can_go_forward(self.history.can_go_forward());
        let window = self.window.clone_strong();
        let page = PageView::get(&window);
        let refining = matches!(self.history.current(), Place::Search(_))
            && page.get_kind() == PageKind::Search;
        if !refining {
            page.set_turn(page.get_turn().wrapping_add(1));
        }
        self.failed = false;
        if self.history.current() != &Place::Themes {
            self.put_themes_away();
        }
        if self.history.current() != &Place::Equalizer {
            self.leave_equalizer();
        }
        page.set_failed(false);
        self.sing_along();
        if !matches!(self.history.current(), Place::Site { .. }) {
            self.close_site();
        }
        match self.history.current().clone() {
            Place::Home => {
                page.set_kind(PageKind::Home);
                page.set_header(Header::default());
            }
            Place::Entity(uri) => {
                self.preview(&uri);
                self.ask(Query::Open(uri));
            }
            Place::Search(text) => {
                page.set_loading(true);
                if page.get_kind() != PageKind::Search {
                    self.clear_results();
                }
                page.set_header(Header::default());
                page.set_kind(PageKind::Search);
                self.ask(Query::Search(text));
            }
            Place::Account => self.unfold(PageKind::Account),
            Place::Profile => self.unfold(PageKind::Profile),
            Place::Settings => {
                self.unfold(PageKind::Settings);
                self.weigh_cache();
            }
            Place::Themes => {
                self.show_themes();
                self.unfold(PageKind::Themes);
            }
            Place::Editor => self.unfold(PageKind::Editor),
            Place::Guide => self.unfold(PageKind::Guide),
            Place::Discord => self.unfold(PageKind::Discord),
            Place::Listening => {
                self.show_listening();
                self.unfold(PageKind::Listening);
            }
            Place::Blocked => self.unfold(PageKind::Blocked),
            Place::Shortcuts => self.unfold(PageKind::Shortcuts),
            Place::Equalizer => {
                self.open_equalizer();
                self.unfold(PageKind::Equalizer);
            }
            Place::Site { title, address } => {
                self.unfold(PageKind::Site);
                self.show_site(title, &address);
            }
            Place::Lyrics => {
                Lyrics::get(&window).set_active(-1);
                page.set_kind(PageKind::Lyrics);
                page.set_header(Header::default());
            }
        }
    }

    fn unfold(&self, kind: PageKind) {
        let page = PageView::get(&self.window);
        page.set_kind(kind);
        page.set_header(Header::default());
    }

    fn preview(&mut self, uri: &str) {
        let entity = self
            .glimpse(uri)
            .unwrap_or_else(|| Entity::glimpse(uri, "", None));
        let page = Page {
            kind: ItemKind::of(uri),
            entity,
            songs: Vec::new(),
            saved: false,
            albums: Vec::new(),
            playlists: Vec::new(),
        };
        self.present(page, false);
    }

    pub(super) fn glimpse(&self, uri: &str) -> Option<Entity> {
        if is_liked_songs(uri) {
            return Some(Entity::glimpse(uri, "Titres likés", None));
        }
        if let Some(entity) = self.known.entities.get(uri) {
            return Some(entity.clone());
        }
        if let Some(item) = self.library.iter().find(|item| item.uri == uri) {
            return Some(Entity::glimpse(uri, &item.name, None));
        }
        let shown = self.page.iter().flat_map(|open| &open.cards);
        let shelves = self.shelves.values().chain(shown);
        let card = shelves
            .map(|showcase| &showcase.cards)
            .chain(&self.results)
            .find_map(|entries| entries.find(uri));
        if let Some((title, cover)) = card {
            return Some(Entity::glimpse(uri, &title, cover));
        }
        [&self.page_songs, &self.result_songs, &self.queue]
            .into_iter()
            .flat_map(|songs| &songs.list)
            .find(|song| {
                song.details
                    .as_ref()
                    .is_some_and(|details| details.album_uri.as_deref() == Some(uri))
            })
            .map(|song| Entity::glimpse(uri, &song.album, song.cover.clone()))
    }

    fn clear_results(&mut self) {
        let view = Results::get(&self.window);
        self.results.clear();
        self.result_songs.replace(Vec::new(), &mut self.gallery);
        view.set_best(EntryRow::default());
        view.set_featured(ModelRc::default());
        view.set_artists(ModelRc::default());
        view.set_albums(ModelRc::default());
        view.set_playlists(ModelRc::default());
        view.set_filter(SearchFilter::All);
    }

    pub(super) fn open_related(&mut self, song: &str, artist: bool) {
        let details = self.song(song).and_then(|song| song.details);
        let related = details.and_then(|details| {
            if artist {
                details.artist_uri
            } else {
                details.album_uri
            }
        });
        if let Some(uri) = related {
            self.go(Place::Entity(uri));
        }
    }
}
