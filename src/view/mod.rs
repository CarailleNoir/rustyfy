mod absence;
mod artwork;
mod bench;
mod blocked;
mod brushes;
mod costume;
mod desk;
mod equalizer;
mod history;
mod listening;
mod manual;
mod menus;
mod navigation;
mod nights;
mod outlets;
mod palette;
mod picks;
mod poses;
mod preferences;
mod presence;
mod rows;
mod singing;
mod sleep;
mod staging;
mod studio;
mod tuners;
mod twins;
mod updates;
mod web;
mod wiring;
mod workshop;

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, HashMap};
use std::rc::{Rc, Weak};
use std::sync::Arc;
use std::sync::mpsc::Sender;
use std::time::{Duration, Instant};

use rustyfy_theme::Theme;
use slint::{Color, ComponentHandle, Global, ModelRc, SharedString, Timer, VecModel};

use self::absence::Absence;
use self::artwork::Gallery;
use self::equalizer::Mixing;
use self::history::{History, Place};
use self::listening::Favourites;
use self::menus::{Editing, Retouch};
use self::palette::Choice;
use self::poses::Pose;
use self::rows::{Arrangement, Entries, Songs, entry_row, long_duration, thousands};
use self::singing::Singing;
use self::sleep::Sleep;
use self::staging::Stagehand;
use self::workshop::Workshop;
use crate::catalog::{Artist, Details, News, Page, Query, Results, Shelf, ShelfSlot};
use crate::covers::{Artwork, CoverKey, CoverSize, Tint};
use crate::discord;
use crate::fonts;
use crate::host::{Frame, MediaPanel, Poster, Store, Taskbar, WebPanel, memory_of};
use crate::journal::{Journal, Stopwatch};
use crate::lyrics;
use crate::mixer::{Order, Scope};
use crate::player::{Command, Context, Event, Playback, Program};
use crate::settings::Settings;
use crate::spotify::{
    Entity, ItemKind, LibraryItem, Match, Repeat, Song, User, is_liked_songs, liked_songs,
};
use crate::themes::Wardrobe;
use crate::ui::Page as PageView;
use crate::ui::{
    Account, AppWindow, EntryRow, Header, Home, Library, LibraryOrder, PageKind, Player,
    Preferences, Queue, RepeatMode, Results as ResultsView, Session, Shelf as LibraryShelf,
    ShelfRow, SidePanel, SongSource, SortKey, Stage,
};
use crate::update::Release;
use crate::words;

const MEBIBYTE: usize = 1024 * 1024;
const SHORTCUTS: usize = 8;
const SHELF_CARDS: usize = 20;
const NOTICE_TIME: Duration = Duration::from_secs(4);
const UNDO_TIME: Duration = Duration::from_secs(12);
const LIKED_TINT: Tint = Tint([83, 60, 160]);
const NEUTRAL_TINT: Tint = Tint([83, 83, 83]);

pub struct Links {
    pub commands: Sender<Command>,
    pub queries: Sender<Query>,
    pub covers: Sender<CoverKey>,
    pub lyrics: Sender<lyrics::Request>,
    pub discord: Sender<discord::Message>,
    pub sound: Sender<Order>,
    pub scope: Arc<Scope>,
}

pub struct View {
    window: AppWindow,
    commands: Sender<Command>,
    queries: Sender<Query>,
    gallery: Gallery,
    history: History,
    failed: bool,
    user: User,
    library: Vec<LibraryItem>,
    known: Known,
    library_rows: Entries,
    playlist_rows: Entries,
    shortcuts: Entries,
    shelves: BTreeMap<ShelfSlot, Showcase>,
    page: Option<OpenPage>,
    page_songs: Songs,
    results: Vec<Entries>,
    result_songs: Songs,
    queue: Songs,
    playback: Playback,
    painted: Option<String>,
    heard_at: Instant,
    singing: Singing,
    artist: Option<Entity>,
    notice: Timer,
    media: Option<MediaPanel>,
    taskbar: Option<Taskbar>,
    settings: Settings,
    own: Entries,
    missing: HashMap<CoverKey, Absence>,
    second_look: Timer,
    store: Option<Store>,
    handle: Option<isize>,
    discord: Sender<discord::Message>,
    workshop: Workshop,
    stage: Stagehand,
    editing: Editing,
    web: Option<WebPanel>,
    web_frame: Frame,
    release: Option<Release>,
    update_checked: Option<Instant>,
    restarting: Rc<Cell<bool>>,
    me: Weak<RefCell<View>>,
    undo: Option<Undo>,
    sought: Option<String>,
    hunted: Option<String>,
    journal: Journal,
    watch: Stopwatch,
    listened: Songs,
    sleep: Sleep,
    pose: Pose,
    choices: Vec<Choice>,
    twins: Vec<(usize, String)>,
    mixing: Mixing,
    favourites: [Favourites; 2],
}

enum Undo {
    Ask(Query),
    Theme(Box<Theme>, String),
    Wear(Box<Theme>),
    Ban(String),
}

#[derive(Default)]
struct Known {
    entities: HashMap<String, Entity>,
    retouches: HashMap<String, Retouch>,
    avatar: Option<String>,
}

struct Showcase {
    overline: &'static str,
    title: SharedString,
    cards: Entries,
}

struct OpenPage {
    page: Page,
    cards: Vec<Showcase>,
    complete: bool,
}

impl Showcase {
    fn row(&self) -> ShelfRow {
        ShelfRow {
            overline: self.overline.into(),
            title: self.title.clone(),
            cards: self.cards.model(),
        }
    }
}

impl View {
    pub fn new(
        window: AppWindow,
        links: Links,
        settings: Settings,
        store: Option<Store>,
    ) -> Rc<RefCell<Self>> {
        let wardrobe = Wardrobe::open(store.as_ref().map(Store::themes));
        let journal = Journal::open(store.as_ref().map(Store::journal));
        let mut view = Self {
            window,
            commands: links.commands,
            queries: links.queries,
            gallery: Gallery::new(links.covers),
            history: History::new(),
            failed: false,
            user: User::default(),
            library: Vec::new(),
            known: Known::default(),
            library_rows: Entries::new(CoverSize::Row),
            playlist_rows: Entries::new(CoverSize::Row),
            shortcuts: Entries::new(CoverSize::Row),
            shelves: BTreeMap::new(),
            page: None,
            page_songs: Songs::default(),
            results: Vec::new(),
            result_songs: Songs::default(),
            queue: Songs::default(),
            playback: Playback::default(),
            painted: None,
            heard_at: Instant::now(),
            singing: Singing::new(links.lyrics),
            artist: None,
            notice: Timer::default(),
            media: None,
            taskbar: None,
            settings,
            own: Entries::new(CoverSize::Card),
            missing: HashMap::new(),
            second_look: Timer::default(),
            store,
            handle: None,
            discord: links.discord,
            workshop: Workshop::new(wardrobe),
            stage: Stagehand::default(),
            editing: Editing::default(),
            web: None,
            web_frame: Frame::default(),
            release: None,
            update_checked: None,
            restarting: Rc::default(),
            me: Weak::new(),
            undo: None,
            sought: None,
            hunted: None,
            journal,
            watch: Stopwatch::default(),
            listened: Songs::default(),
            sleep: Sleep::default(),
            pose: Pose::default(),
            choices: Vec::new(),
            twins: Vec::new(),
            mixing: Mixing::new(links.sound, links.scope),
            favourites: Default::default(),
        };
        Library::get(&view.window).set_entries(view.library_rows.model());
        Library::get(&view.window).set_playlists(view.playlist_rows.model());
        Home::get(&view.window).set_shortcuts(view.shortcuts.model());
        PageView::get(&view.window).set_songs(view.page_songs.model());
        ResultsView::get(&view.window).set_songs(view.result_songs.model());
        Queue::get(&view.window).set_songs(view.queue.model());
        view.present_settings();
        view.apply_bans();
        view.recall_moment();
        view.show_last();
        view.present_discord();
        view.prepare_equalizer();
        view.prepare_workshop();
        let view = Rc::new(RefCell::new(view));
        view.borrow_mut().me = Rc::downgrade(&view);
        wiring::connect(&view);
        singing::start(&view);
        view
    }

    pub fn restarting(&self) -> Rc<Cell<bool>> {
        Rc::clone(&self.restarting)
    }

    pub fn apply(&mut self, event: Event) {
        let session = Session::get(&self.window);
        match event {
            Event::Ready => {
                session.set_stage(Stage::Ready);
                self.ask(Query::Welcome);
                if !Preferences::get(&self.window).get_cache().is_empty() {
                    self.weigh_cache();
                }
                self.follow_update_policy();
            }
            Event::Installing(percent) => {
                session.set_stage(Stage::Installing);
                session.set_progress(percent.into());
            }
            Event::Installed(engine) => {
                fonts::dress(&self.window, &engine);
                session.set_stage(Stage::Starting);
            }
            Event::LoginRequired => {
                session.set_stage(Stage::Login);
                self.forget_user();
            }
            Event::LoginOpened => session.set_stage(Stage::Opened),
            Event::Playback(playback) => self.show_playback(*playback),
            Event::Queue { songs, movable } => {
                Queue::get(&self.window).set_movable(movable);
                let unknown = songs
                    .iter()
                    .filter(|song| song.details.is_none())
                    .map(|song| song.uri.clone())
                    .collect::<Vec<_>>();
                self.queue.update(songs, &mut self.gallery);
                if !unknown.is_empty() {
                    self.ask(Query::Describe(unknown));
                }
            }
            Event::Outlets { outlets, awaited } => self.show_outlets(outlets, awaited),
            Event::Sound(report) => self.hear_report(report),
            Event::Ended => self.sleep_between_songs(),
            Event::Upcoming(cover) => {
                self.gallery.piece(Some(&cover), CoverSize::Large);
            }
            Event::Memory(bytes) => {
                let pages = self.web.as_ref().map(WebPanel::processes);
                let bytes = bytes + memory_of(&pages.unwrap_or_default());
                session.set_memory(format!("{} Mo de RAM utilisés", bytes / MEBIBYTE).into());
            }
            Event::Rival => session.set_stage(Stage::Rival),
            Event::Unavailable(message) => {
                session.set_stage(Stage::Failed);
                session.set_problem(message.into());
            }
            Event::Failure(message) => self.notify(&message),
        }
    }

    pub fn learn(&mut self, news: News) {
        match news {
            News::User { user, avatar } => {
                let session = Session::get(&self.window);
                session.set_user(user.display_name.as_str().into());
                session.set_avatar(self.gallery.image(avatar.as_deref(), CoverSize::Row));
                self.user = user;
                self.known.avatar = avatar;
                self.show_account();
            }
            News::Created(playlist) => self.open(&playlist),
            News::Removed { playlist, songs } => {
                let message = match songs.len() {
                    1 => "Supprimé de la playlist".to_owned(),
                    count => format!("{count} titres supprimés de la playlist"),
                };
                self.offer_undo(&message, Undo::Ask(Query::PutBack { playlist, songs }));
            }
            News::StillRemoved { playlist, songs } => {
                let message = match songs.len() {
                    1 => "Un titre n’a pas pu être remis".to_owned(),
                    count => format!("{count} titres n’ont pas pu être remis"),
                };
                self.offer_undo(&message, Undo::Ask(Query::PutBack { playlist, songs }));
            }
            News::Whereabouts { song, playlists } => {
                if self.sought.take_if(|sought| *sought == song).is_some() {
                    self.show_places(&song, &playlists);
                }
            }
            News::Edited { playlist, change } => self.retouch(playlist, change),
            News::Library(items) => {
                self.library = items;
                self.show_library();
            }
            News::Entities(entities) => {
                let retouches = &mut self.known.retouches;
                let named = entities.into_iter().map(|mut entity| {
                    if let Some(retouch) = retouches.get_mut(&entity.uri) {
                        retouch.settle(&mut entity);
                    }
                    (entity.uri.clone(), entity)
                });
                self.known.entities.extend(named);
                self.show_library();
                self.show_faces();
            }
            News::Release(uri) => self.go(Place::Entity(uri)),
            News::Shelf(cards) => self.show_shelf(&cards),
            News::Page(page) => self.show_page(*page),
            News::Songs { page, details } => self.describe_songs(&page, &details),
            News::Play {
                songs,
                context: name,
                uri,
            } => self.order(Command::PlaySong {
                index: self.page_songs.first_allowed(&songs, self.playback.shuffle),
                songs,
                context: Context { uri, name },
            }),
            News::Inspected { uri, sheet } => self.show_editing(&uri, sheet),
            News::HomeComplete => {
                let home = Home::get(&self.window);
                home.set_complete(true);
                home.set_mixes_awaited(false);
            }
            News::PageFailure { place, message } => self.show_failure(&place, &message),
            News::Results(results) => self.show_results(*results),
            News::QueueDetails(details) => {
                self.queue.describe(&details, &mut self.gallery);
                self.listened.describe(&details, &mut self.gallery);
            }
            News::About(artist) => self.show_artist(*artist),
            News::Saved { uri, saved } => self.mark_saved(&uri, saved),
            News::SavedSongs { songs, saved } => self.mark_all_saved(songs, saved),
            News::Notice(message) | News::Failure(message) => self.notify(&message),
        }
    }

    pub fn hang(&mut self, key: &CoverKey, artwork: Option<Artwork>) {
        let Some(artwork) = artwork else {
            self.gallery.forget(key);
            self.missing.entry(key.clone()).or_default().repeat();
            return;
        };
        self.missing.remove(key);
        let piece = self.gallery.store(key.clone(), artwork);
        let image = &piece.image;
        for entries in [&self.library_rows, &self.playlist_rows, &self.shortcuts]
            .into_iter()
            .chain(&self.results)
        {
            entries.set_cover(key, image);
        }
        let shown = self.page.iter().flat_map(|open| &open.cards);
        for showcase in self.shelves.values().chain(shown) {
            showcase.cards.set_cover(key, image);
        }
        self.own.set_cover(key, image);
        if let Some(best) = self.results.first() {
            ResultsView::get(&self.window).set_best(best.first());
        }
        for songs in [
            &self.page_songs,
            &self.result_songs,
            &self.queue,
            &self.listened,
        ] {
            songs.set_cover(key, image);
        }
        for favourites in &self.favourites {
            favourites.set_cover(key, image);
        }
        if key.size == CoverSize::Row && self.known.avatar.as_ref() == Some(&key.url) {
            Session::get(&self.window).set_avatar(image.clone());
        }
        if key.size != CoverSize::Large {
            return;
        }
        if self.known.avatar.as_ref() == Some(&key.url) {
            Account::get(&self.window).set_picture(image.clone());
        }
        if self.playback.cover.as_ref() == Some(&key.url) {
            let cover = key.url.clone();
            self.paint_playing(Some(&cover));
        }
        if self.artist_cover() == Some(&key.url) {
            Player::get(&self.window).set_artist_cover(image.clone());
        }
        if self.page_cover() == Some(&key.url) {
            self.show_header();
        }
    }

    fn look_again(&mut self) {
        self.missing.retain(|_, absence| absence.is_hopeful());
        for (key, _) in self.missing.iter().filter(|(_, absence)| absence.is_due()) {
            self.gallery.piece(Some(&key.url), key.size);
        }
        self.check_updates_again();
    }

    fn paint_playing(&mut self, cover: Option<&str>) {
        let piece = self.gallery.largest(cover);
        let unchanged = cover.is_some() && self.painted.as_deref() == cover;
        if piece.is_none() && unchanged {
            return;
        }
        self.painted = cover.filter(|_| piece.is_some()).map(str::to_owned);
        let tint = piece.as_ref().map_or(NEUTRAL_TINT, |piece| piece.tint);
        let player = Player::get(&self.window);
        player.set_tint(color(tint));
        let picture = piece.as_ref().map(|piece| piece.image.clone());
        player.set_cover(picture.unwrap_or_default());
        self.light_scene(cover, piece.as_ref());
        self.light_room();
    }

    fn artist_cover(&self) -> Option<&String> {
        self.artist.as_ref()?.image_url.as_ref()
    }

    fn page_cover(&self) -> Option<&String> {
        self.page.as_ref()?.page.entity.image_url.as_ref()
    }

    fn ask(&self, query: Query) {
        let _ = self.queries.send(query);
    }

    fn order(&self, command: Command) {
        if command.starts_something() && Session::get(&self.window).get_stage() == Stage::Starting {
            self.notify("Ça démarre dans un instant…");
        }
        let _ = self.commands.send(command);
    }

    fn notify(&self, message: &str) {
        self.announce(message, NOTICE_TIME);
    }

    fn announce(&self, message: &str, time: Duration) {
        let session = Session::get(&self.window);
        session.set_undo(SharedString::default());
        session.set_message(message.into());
        let weak = self.window.as_weak();
        self.notice
            .start(slint::TimerMode::SingleShot, time, move || {
                if let Some(window) = weak.upgrade() {
                    Session::get(&window).set_message(SharedString::default());
                }
            });
    }

    fn offer_undo(&mut self, message: &str, undo: Undo) {
        self.undo = Some(undo);
        self.announce(message, UNDO_TIME);
        Session::get(&self.window).set_undo("Annuler".into());
    }

    fn undo(&mut self) {
        Session::get(&self.window).set_message(SharedString::default());
        match self.undo.take() {
            Some(Undo::Ask(query)) => self.ask(query),
            Some(Undo::Theme(theme, source)) => self.bring_back(*theme, &source),
            Some(Undo::Wear(theme)) => self.wear(*theme),
            Some(Undo::Ban(uri)) => self.lift_ban(&uri),
            None => {}
        }
    }

    fn songs(&self, source: SongSource) -> &Songs {
        match source {
            SongSource::Page => &self.page_songs,
            SongSource::Search => &self.result_songs,
            SongSource::Queue => &self.queue,
            SongSource::History => &self.listened,
        }
    }

    fn reveal(&mut self, source: SongSource, first: usize) {
        let songs = match source {
            SongSource::Page => &mut self.page_songs,
            SongSource::Search => &mut self.result_songs,
            SongSource::Queue => &mut self.queue,
            SongSource::History => &mut self.listened,
        };
        songs.reveal(first, &mut self.gallery);
    }

    fn play_song(&mut self, source: SongSource, index: usize) {
        let songs: Arc<[Song]> = self.songs(source).visible().cloned().collect();
        let context = match (source, &self.page) {
            (SongSource::Queue, _) => {
                self.order(Command::PlayQueued { songs, index });
                return;
            }
            (SongSource::Page, Some(open)) => Context {
                uri: open.page.entity.uri.clone(),
                name: open.page.entity.name.clone(),
            },
            _ => Context::default(),
        };
        self.order(Command::PlaySong {
            songs,
            index,
            context,
        });
    }

    fn play_alone(&mut self, song: Song) {
        self.order(Command::PlaySong {
            songs: Arc::from([song]),
            index: 0,
            context: Context::default(),
        });
    }

    fn arrange_songs(&mut self) {
        let page = PageView::get(&self.window);
        let arrangement = Arrangement {
            words: words::fold(page.get_words().trim()),
            key: page.get_sort(),
            descending: page.get_descending(),
        };
        self.page_songs.arrange(arrangement, &mut self.gallery);
        self.count_picks();
    }

    fn enqueue(&mut self, uri: &str) {
        if let Some(song) = self.song(uri) {
            self.order(Command::Enqueue(Box::new(song)));
            self.notify("Ajouté à la file d’attente");
        }
    }

    fn unqueue(&mut self, rank: usize) {
        if let Some(song) = self.queue.list.get(rank) {
            let uri = song.uri.clone();
            self.order(Command::Unqueue { rank, uri });
        }
    }

    fn play_next(&mut self, uri: &str) {
        if let Some(song) = self.song(uri) {
            self.order(Command::PlayNext(Box::new(song)));
            self.notify("Ce titre passe juste après");
        }
    }

    fn play_context(&mut self, uri: &str) {
        let loaded = self
            .page
            .as_ref()
            .filter(|open| open.page.entity.uri == uri)
            .and_then(|_| self.page_songs.list.first());
        if loaded.is_some() && self.page_songs.is_arranged() {
            self.play_shown();
            return;
        }
        match (is_liked_songs(uri), loaded) {
            (true, Some(_)) => self.play_shown(),
            (true, None) => self.ask(Query::Play(uri.to_owned())),
            (false, loaded) => {
                let name = self.glimpse(uri).map(|entity| entity.name);
                let first = loaded.cloned().or_else(|| {
                    self.glimpse(uri).map(|entity| Song {
                        name: entity.name,
                        cover: entity.image_url,
                        ..Song::default()
                    })
                });
                self.order(Command::PlayContext {
                    context: Context {
                        uri: uri.to_owned(),
                        name: name.unwrap_or_default(),
                    },
                    first: first.map(Box::new),
                });
            }
        }
    }

    fn play_shown(&mut self) {
        match self.page_songs.start(self.playback.shuffle) {
            Some(row) => self.play_song(SongSource::Page, row),
            None => self.notify("Rien à lire ici"),
        }
    }

    fn liked_row(&self) -> EntryRow {
        EntryRow {
            uri: liked_songs(&self.user.uri()).into(),
            title: "Titres likés".into(),
            subtitle: format!("Playlist • {}", self.user.display_name).into(),
            pinned: true,
            liked: true,
            ..EntryRow::default()
        }
    }

    fn library_row(&self, item: &LibraryItem) -> (EntryRow, Option<String>) {
        let entity = self.known.entities.get(&item.uri);
        let owner = entity
            .map(Entity::artist_names)
            .filter(|names| !names.is_empty())
            .unwrap_or_else(|| item.artists.clone())
            .join(", ");
        let kind = ItemKind::of(&item.uri);
        let label = match kind {
            ItemKind::Artist => "Artiste",
            ItemKind::Album => "Album",
            ItemKind::Show => "Podcast",
            _ => "Playlist",
        };
        let subtitle = if owner.is_empty() || kind == ItemKind::Artist {
            label.to_owned()
        } else {
            format!("{label} • {owner}")
        };
        let row = EntryRow {
            uri: item.uri.as_str().into(),
            title: item.name.as_str().into(),
            subtitle: subtitle.into(),
            round: kind == ItemKind::Artist,
            ..EntryRow::default()
        };
        (row, entity.and_then(|entity| entity.image_url.clone()))
    }

    fn show_library(&mut self) {
        let filter = Library::get(&self.window).get_shelf();
        let wanted = match filter {
            LibraryShelf::All => None,
            LibraryShelf::Playlists => Some(ItemKind::Playlist),
            LibraryShelf::Albums => Some(ItemKind::Album),
            LibraryShelf::Artists => Some(ItemKind::Artist),
        };
        let liked = self.liked_row();
        let all: Vec<_> = self
            .library
            .iter()
            .map(|item| (ItemKind::of(&item.uri), self.library_row(item)))
            .collect();
        let library = Library::get(&self.window);
        let sought = words::fold(library.get_words().trim());
        let mut shown: Vec<_> = all
            .iter()
            .filter(|(kind, _)| wanted.is_none_or(|wanted| wanted == *kind))
            .map(|(_, row)| row.clone())
            .filter(|(row, _)| {
                sought.is_empty()
                    || words::contains(&format!("{} {}", row.title, row.subtitle), &sought)
            })
            .collect();
        match library.get_order() {
            LibraryOrder::Recent => {}
            LibraryOrder::Name => shown.sort_by_cached_key(|(row, _)| words::fold(&row.title)),
            LibraryOrder::Author => shown.sort_by_cached_key(|(row, _)| {
                (words::fold(&row.subtitle), words::fold(&row.title))
            }),
        }
        let known = !self.user.username.is_empty();
        let listed = matches!(filter, LibraryShelf::All | LibraryShelf::Playlists);
        let pinned = (known && listed && words::contains(&liked.title, &sought))
            .then(|| (liked.clone(), None));
        self.library_rows
            .replace(pinned.into_iter().chain(shown), &mut self.gallery);
        let mine: Vec<_> = all
            .iter()
            .filter(|(_, (row, _))| self.owns(row.uri.as_str()))
            .map(|(_, row)| row.clone())
            .collect();
        self.own.replace(mine.iter().cloned(), &mut self.gallery);
        self.playlist_rows.replace(mine, &mut self.gallery);
        self.show_shortcuts(liked, &all);
        self.show_profile();
    }

    fn show_shortcuts(&mut self, liked: EntryRow, all: &[(ItemKind, (EntryRow, Option<String>))]) {
        let shortcuts =
            std::iter::once((liked, None)).chain(all.iter().map(|(_, row)| row.clone()));
        self.shortcuts
            .replace(shortcuts.take(SHORTCUTS), &mut self.gallery);
        self.show_library_shelf(ShelfSlot::Artists, all, ItemKind::Artist, "Vos artistes");
        self.show_library_shelf(
            ShelfSlot::Albums,
            all,
            ItemKind::Album,
            "Vos albums et singles",
        );
        self.show_shelves();
    }

    fn show_library_shelf(
        &mut self,
        slot: ShelfSlot,
        all: &[(ItemKind, (EntryRow, Option<String>))],
        wanted: ItemKind,
        title: &str,
    ) {
        let mut cards = Entries::new(CoverSize::Card);
        cards.replace(
            all.iter()
                .filter(|(kind, _)| *kind == wanted)
                .take(SHELF_CARDS)
                .map(|(_, row)| row.clone()),
            &mut self.gallery,
        );
        self.shelves.insert(
            slot,
            Showcase {
                overline: "",
                title: title.into(),
                cards,
            },
        );
    }

    fn show_shelf(&mut self, cards: &Shelf) {
        let (overline, title) = match cards.slot {
            ShelfSlot::MadeForYou => ("Conçu pour", self.user.display_name.as_str()),
            ShelfSlot::Radios => (
                "Sans interruption, inspirée de vos titres et artistes préférés.",
                "Radios recommandées",
            ),
            ShelfSlot::Artists => ("", "Vos artistes"),
            ShelfSlot::Albums => ("", "Vos albums et singles"),
            ShelfSlot::Podcasts => ("", "Podcasts populaires"),
        };
        let title = title.into();
        let entries = Entries::of_matches(&cards.cards, CoverSize::Card, &mut self.gallery);
        if cards.slot == ShelfSlot::MadeForYou {
            entries.hide_titles();
        }
        if cards.slot == ShelfSlot::MadeForYou {
            Home::get(&self.window).set_mixes_awaited(false);
        }
        self.shelves.insert(
            cards.slot,
            Showcase {
                overline,
                title,
                cards: entries,
            },
        );
        self.show_shelves();
    }

    fn show_shelves(&self) {
        let rows = |podcasts: bool| {
            let shown: VecModel<ShelfRow> = self
                .shelves
                .iter()
                .filter(|(slot, _)| (**slot == ShelfSlot::Podcasts) == podcasts)
                .map(|(_, showcase)| showcase.row())
                .filter(|row| slint::Model::row_count(&row.cards) > 0)
                .collect();
            ModelRc::new(shown)
        };
        let home = Home::get(&self.window);
        home.set_music(rows(false));
        home.set_podcasts(if self.settings.podcasts {
            rows(true)
        } else {
            ModelRc::default()
        });
    }

    fn show_page(&mut self, mut page: Page) {
        if self.history.current() != &Place::Entity(page.entity.uri.clone()) {
            return;
        }
        if let Some(retouch) = self.known.retouches.get_mut(&page.entity.uri) {
            retouch.settle(&mut page.entity);
        }
        self.present(page, true);
    }

    fn show_failure(&mut self, place: &str, message: &str) {
        let concerned = match self.history.current() {
            Place::Entity(uri) => uri == place,
            Place::Search(text) => text == place,
            _ => false,
        };
        if concerned {
            let view = PageView::get(&self.window);
            view.set_loading(false);
            let empty = match self.history.current() {
                Place::Search(_) => true,
                _ => self.page_songs.list.is_empty(),
            };
            self.failed = empty;
            view.set_failed(empty);
            if empty {
                return;
            }
        }
        self.notify(message);
    }

    fn present(&mut self, mut page: Page, complete: bool) {
        let view = PageView::get(&self.window);
        let mut cards = Vec::new();
        let (short, long): (Vec<Match>, Vec<Match>) =
            page.albums.iter().cloned().partition(Match::is_short);
        for (title, matches) in [
            (
                if short.is_empty() {
                    "Discographie"
                } else {
                    "Albums"
                }
                .to_owned(),
                &long,
            ),
            ("Singles et EP".to_owned(), &short),
            (format!("Avec {}", page.entity.name), &page.playlists),
        ] {
            if !matches.is_empty() {
                cards.push(Showcase {
                    overline: "",
                    title: title.into(),
                    cards: Entries::of_matches(matches, CoverSize::Card, &mut self.gallery),
                });
            }
        }
        let shelves: VecModel<ShelfRow> = cards.iter().map(Showcase::row).collect();
        let songs = std::mem::take(&mut page.songs);
        let same = self
            .page
            .as_ref()
            .is_some_and(|open| open.complete && open.page.entity.uri == page.entity.uri);
        if same {
            self.page_songs.update(songs, &mut self.gallery);
        } else {
            view.set_words(SharedString::default());
            view.set_sort(SortKey::Original);
            view.set_descending(false);
            self.page_songs.replace(Vec::new(), &mut self.gallery);
            self.arrange_songs();
            self.page_songs.replace(songs, &mut self.gallery);
        }
        self.count_picks();
        let view = PageView::get(&self.window);
        view.set_total(i32::try_from(self.page_songs.list.len()).unwrap_or(i32::MAX));
        view.set_shelves(ModelRc::new(shelves));
        view.set_loading(!complete);
        view.set_kind(if page.kind == ItemKind::Artist {
            PageKind::Artist
        } else {
            PageKind::Collection
        });
        self.page = Some(OpenPage {
            page,
            cards,
            complete,
        });
        self.show_header();
        let uri = self.page.as_ref().map(|open| open.page.entity.uri.clone());
        if complete && uri.is_some() && self.hunted == uri {
            self.find_twins(&uri.unwrap_or_default());
        }
    }

    fn show_header(&mut self) {
        let Some(open) = &self.page else {
            return;
        };
        let page = &open.page;
        let liked = is_liked_songs(&page.entity.uri);
        let piece = self.gallery.largest(page.entity.image_url.as_deref());
        let tint = match &piece {
            _ if liked => LIKED_TINT,
            Some(piece) => piece.tint,
            None => NEUTRAL_TINT,
        };
        let header = Header {
            uri: page.entity.uri.as_str().into(),
            category: match page.kind {
                ItemKind::Album if !page.entity.kind.is_empty() => page.entity.kind.as_str(),
                ItemKind::Album => "Album",
                ItemKind::Show => "Podcast",
                ItemKind::Artist => "Artiste",
                _ => "Playlist",
            }
            .into(),
            title: page.entity.name.as_str().into(),
            owner: page.entity.artist_names().join(", ").into(),
            detail: if open.complete {
                header_detail(page, &self.page_songs).into()
            } else {
                SharedString::default()
            },
            description: if page.kind == ItemKind::Playlist {
                page.entity.description.as_str().into()
            } else {
                SharedString::default()
            },
            footer: page
                .entity
                .field("copyright")
                .filter(|_| page.kind == ItemKind::Album)
                .map(|text| text.replace(" | ", "\n"))
                .unwrap_or_default()
                .into(),
            tint: color(tint),
            liked,
            verified: page.entity.is_verified(),
            saved: page.saved,
            savable: !liked,
            owned: self.is_mine(&page.entity),
        };
        let view = PageView::get(&self.window);
        let same = view.get_header().uri == header.uri;
        view.set_header(header);
        if piece.is_some() || !same {
            view.set_cover(piece.map(|piece| piece.image).unwrap_or_default());
        }
    }

    fn describe_songs(&mut self, page: &str, details: &Details) {
        match self.history.current() {
            Place::Entity(uri) if uri == page => {
                self.page_songs.describe(details, &mut self.gallery);
                self.show_header();
            }
            Place::Search(text) if text == page => {
                self.result_songs.describe(details, &mut self.gallery);
            }
            _ => {}
        }
    }

    fn show_results(&mut self, results: Results) {
        if self.history.current() != &Place::Search(results.text.clone()) {
            return;
        }
        let view = ResultsView::get(&self.window);
        let found = results.page;
        let gallery = &mut self.gallery;
        let best = found.artists.first().or_else(|| found.albums.first());
        let mut card = Entries::new(CoverSize::Row);
        card.replace(
            best.map(|best| (entry_row(best), best.image.clone())),
            gallery,
        );
        let artists = Entries::of_matches(&found.artists, CoverSize::Card, gallery);
        let albums = Entries::of_matches(&found.albums, CoverSize::Card, gallery);
        let playlists = Entries::of_matches(&found.playlists, CoverSize::Card, gallery);
        let recommended: &[Match] = &found.top_recommendations.playlists;
        let featured = Entries::of_matches(recommended, CoverSize::Card, gallery);
        let shelves = VecModel::default();
        if let Some(best) = best.filter(|_| !recommended.is_empty()) {
            shelves.push(ShelfRow {
                overline: SharedString::default(),
                title: format!("Avec {}", best.name).into(),
                cards: featured.model(),
            });
        }
        self.result_songs.replace(found.tracks, gallery);
        view.set_text(results.text.into());
        view.set_best(card.first());
        view.set_featured(ModelRc::new(shelves));
        view.set_artists(artists.model());
        view.set_albums(albums.model());
        view.set_playlists(playlists.model());
        self.results = vec![card, artists, albums, playlists, featured];
        PageView::get(&self.window).set_loading(false);
    }

    fn show_last(&mut self) {
        if let Some(last) = self.settings.last.clone() {
            self.paint_playback(&last);
            let cover = last.cover.clone();
            self.playback = last;
            self.paint_playing(cover.as_deref());
        }
    }

    fn toggle(&mut self) {
        if Session::get(&self.window).get_stage() == Stage::Starting {
            let player = Player::get(&self.window);
            player.set_playing(!player.get_playing());
        }
        self.order(Command::Toggle);
    }

    fn paint_playback(&self, playback: &Playback) {
        let player = Player::get(&self.window);
        player.set_uri(playback.uri.as_str().into());
        player.set_title(playback.title.as_str().into());
        player.set_artists(playback.credits().into());
        player.set_context(playback.context.name.as_str().into());
        player.set_context_uri(playback.context.uri.as_str().into());
        player.set_duration(i32::try_from(playback.duration_ms).unwrap_or_default());
        let position = playback.position_ms.map(|ms| ms.min(playback.duration_ms));
        player.set_position(position.and_then(|ms| i32::try_from(ms).ok()).unwrap_or(-1));
        player.set_playing(playback.playing);
        player.set_advertisement(playback.program == Program::Advertisement);
        player.set_saved(playback.saved);
        player.set_shuffle(playback.shuffle);
        player.set_volume(playback.volume.unwrap_or_default());
        player.set_repeat(match playback.repeat {
            Repeat::Off => RepeatMode::Off,
            Repeat::Context => RepeatMode::Context,
            Repeat::Track => RepeatMode::Track,
        });
    }

    fn show_playback(&mut self, playback: Playback) {
        self.paint_playback(&playback);
        let window = self.window.clone_strong();
        let player = Player::get(&window);
        let cover = playback.cover.as_deref();
        self.paint_playing(cover);
        if playback.artist_uri != self.playback.artist_uri {
            player.set_artist_name(SharedString::default());
            player.set_artist_uri(playback.artist_uri.clone().unwrap_or_default().into());
            self.artist = None;
            if let Some(uri) = &playback.artist_uri {
                self.ask(Query::About(uri.clone()));
            }
        }
        let changed = playback.uri != self.playback.uri;
        self.playback = playback;
        self.follow_listening();
        if changed {
            self.check_sleep();
        }
        self.show_outside();
        self.update_discord();
        self.heard_at = Instant::now();
        self.sing_along();
        if changed && Queue::get(&self.window).get_panel() == SidePanel::Queue {
            self.order(Command::ShowQueue);
        }
    }

    fn show_outside(&mut self) {
        let playback = &self.playback;
        let poster = Poster {
            title: playback.title.clone(),
            artists: playback.credits(),
            cover: playback.cover.clone(),
            playing: playback.playing,
            controllable: playback.program == Program::Music,
        };
        if let Some(taskbar) = &self.taskbar {
            taskbar.show(&poster);
        }
        if let Some(media) = &mut self.media
            && !poster.title.is_empty()
        {
            media.show(poster);
        }
    }

    fn show_artist(&mut self, artist: Artist) {
        if self.playback.artist_uri.as_ref() != Some(&artist.entity.uri) {
            return;
        }
        let player = Player::get(&self.window);
        let entity = artist.entity;
        player.set_artist_name(entity.name.as_str().into());
        player.set_artist_about(entity.description.as_str().into());
        player.set_artist_listeners(listeners(&entity).unwrap_or_default().into());
        player.set_artist_followed(artist.followed);
        player.set_artist_cover(
            self.gallery
                .image(entity.image_url.as_deref(), CoverSize::Large),
        );
        self.artist = Some(entity);
    }

    fn spread_saved(&mut self, uri: &str, saved: bool) {
        for songs in [
            &mut self.page_songs,
            &mut self.result_songs,
            &mut self.queue,
            &mut self.listened,
        ] {
            songs.set_saved(uri, saved);
        }
        self.count_picks();
        self.order(Command::SavedChanged {
            uri: uri.to_owned(),
            saved,
        });
    }

    fn mark_all_saved(&mut self, songs: Vec<String>, saved: bool) {
        for uri in &songs {
            self.spread_saved(uri, saved);
        }
        let place = if saved {
            "ajoutés à"
        } else {
            "supprimés de"
        };
        let message = format!("{} titres {place} Titres likés", songs.len());
        let undo = Query::SaveSongs {
            songs,
            saved: !saved,
        };
        self.offer_undo(&message, Undo::Ask(undo));
    }

    fn mark_saved(&mut self, uri: &str, saved: bool) {
        self.spread_saved(uri, saved);
        if let Some(open) = &mut self.page
            && open.page.entity.uri == uri
        {
            open.page.saved = saved;
            self.show_header();
        }
        if self.playback.artist_uri.as_deref() == Some(uri) {
            Player::get(&self.window).set_artist_followed(saved);
        }
        let song = ItemKind::of(uri) == ItemKind::Track;
        if !saved && self.owns(uri) {
            if self.history.current() == &Place::Entity(uri.to_owned()) {
                self.go(Place::Home);
            }
            self.notify("Playlist supprimée");
            return;
        }
        self.notify(match (song, saved) {
            (true, true) => "Ajouté à Titres likés",
            (true, false) => "Supprimé de Titres likés",
            (false, true) => "Ajouté à la bibliothèque",
            (false, false) => "Supprimé de la bibliothèque",
        });
    }
}

fn color(Tint([red, green, blue]): Tint) -> Color {
    Color::from_rgb_u8(red, green, blue)
}

fn listeners(entity: &Entity) -> Option<String> {
    entity
        .number("monthly_listeners")
        .map(|count| format!("{} auditeurs mensuels", thousands(count)))
}

fn header_detail(page: &Page, songs: &Songs) -> String {
    if page.kind == ItemKind::Artist {
        return listeners(&page.entity).unwrap_or_default();
    }
    let year = page
        .entity
        .field("release_date")
        .filter(|_| page.kind == ItemKind::Album)
        .and_then(|date| date.split('-').next())
        .map(|year| format!("{year} • "))
        .unwrap_or_default();
    let count = songs.list.len();
    let noun = match (page.kind, count) {
        (ItemKind::Show, 0..=1) => "épisode",
        (ItemKind::Show, _) => "épisodes",
        (_, 0..=1) => "titre",
        _ => "titres",
    };
    let known: Option<u64> = songs
        .list
        .iter()
        .map(|song| song.details.as_ref().map(|details| details.duration_ms))
        .sum();
    match known.filter(|total| *total > 0) {
        Some(total) => format!("{year}{count} {noun}, {}", long_duration(total)),
        None => format!("{year}{count} {noun}"),
    }
}
