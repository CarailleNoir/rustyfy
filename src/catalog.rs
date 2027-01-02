use std::cmp::Reverse;
use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::thread;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::keepsake::Keepsake;
use crate::spotify::{
    Client, ClientError, Entity, ItemKind, LibraryItem, Match, PlaylistChange, PlaylistSheet,
    SearchKind, SearchPage, Song, User, is_liked_songs, join,
};

const REMEMBERED_PAGES: usize = 40;
const PREPARED_PAGES: usize = 10;
const REMEMBERED_SONGS: usize = 4000;
const KEPT_PAGES: usize = 12;
const KEPT_SONGS: usize = 1500;
const KEEP_INTERVAL: Duration = Duration::from_secs(30);
const WELCOME_ATTEMPTS: u32 = 15;
const WELCOME_DELAY: Duration = Duration::from_secs(2);
const SONG_BATCH: usize = 40;
const SEARCH_LIMIT: usize = 30;
const SHELF_LIMIT: usize = 10;
const RADIO_ARTISTS: usize = 8;
const EDITOR: &str = "Spotify";

type CatalogResult<T = ()> = Result<T, ClientError>;

#[derive(Debug)]
pub enum Query {
    Welcome,
    Forget,
    Glance(Vec<String>),
    Release(String),
    Open(String),
    Play(String),
    Search(String),
    About(String),
    Describe(Vec<String>),
    Save {
        uri: String,
        saved: bool,
    },
    AddToPlaylist {
        playlist: String,
        content: Vec<String>,
    },
    SaveSongs {
        songs: Vec<String>,
        saved: bool,
    },
    RemoveFromPlaylist {
        playlist: String,
        songs: Vec<(usize, String)>,
    },
    PutBack {
        playlist: String,
        songs: Vec<(usize, String)>,
    },
    Move {
        playlist: String,
        song: String,
        from: usize,
        to: usize,
    },
    Whereabouts {
        song: String,
        playlists: Vec<String>,
    },
    Inspect(String),
    Update {
        playlist: String,
        change: PlaylistChange,
    },
    CreatePlaylist {
        name: String,
        content: Vec<String>,
    },
}

impl Query {
    fn is_visit(&self) -> bool {
        matches!(self, Self::Open(_) | Self::Search(_))
    }
}

#[derive(Debug)]
pub enum News {
    User {
        user: User,
        avatar: Option<String>,
    },
    Library(Vec<LibraryItem>),
    Created(String),
    Edited {
        playlist: String,
        change: PlaylistChange,
    },
    Entities(Vec<Entity>),
    Release(String),
    Shelf(Shelf),
    Page(Box<Page>),
    Songs {
        page: String,
        details: Details,
    },
    Play {
        songs: Arc<[Song]>,
        context: String,
        uri: String,
    },
    Results(Box<Results>),
    QueueDetails(Details),
    About(Box<Artist>),
    Saved {
        uri: String,
        saved: bool,
    },
    SavedSongs {
        songs: Vec<String>,
        saved: bool,
    },
    Inspected {
        uri: String,
        sheet: PlaylistSheet,
    },
    Removed {
        playlist: String,
        songs: Vec<(usize, String)>,
    },
    StillRemoved {
        playlist: String,
        songs: Vec<(usize, String)>,
    },
    Whereabouts {
        song: String,
        playlists: Vec<String>,
    },
    HomeComplete,
    Notice(String),
    PageFailure {
        place: String,
        message: String,
    },
    Failure(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum ShelfSlot {
    MadeForYou,
    Artists,
    Albums,
    Radios,
    Podcasts,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Shelf {
    pub slot: ShelfSlot,
    pub cards: Vec<Match>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Page {
    pub entity: Entity,
    pub kind: ItemKind,
    pub songs: Vec<Song>,
    pub saved: bool,
    pub albums: Vec<Match>,
    pub playlists: Vec<Match>,
}

#[derive(Debug)]
pub struct Details {
    pub entities: Vec<Entity>,
    pub saved: Vec<bool>,
}

impl Details {
    pub fn apply(&self, songs: &mut [Song]) {
        for (entity, &saved) in self.entities.iter().zip(&self.saved) {
            for song in songs.iter_mut().filter(|song| song.uri == entity.uri) {
                song.describe(entity);
                song.saved = saved;
            }
        }
    }
}

#[derive(Debug)]
pub struct Results {
    pub text: String,
    pub page: SearchPage,
}

#[derive(Debug)]
pub struct Artist {
    pub entity: Entity,
    pub followed: bool,
}

enum Task {
    Welcome {
        attempts: u32,
    },
    Library,
    Refresh(String),
    Prepare(String),
    LibraryEntities(Vec<String>),
    MadeForYou,
    Radios(VecDeque<String>, Vec<Match>),
    Podcasts,
    PageSongs {
        page: String,
        uris: Vec<String>,
    },
    SearchSongs {
        text: String,
        uris: Vec<String>,
    },
    Locate {
        song: String,
        left: Vec<String>,
        holders: Vec<String>,
        failure: Option<ClientError>,
    },
}

pub fn run(
    client: &Client,
    file: Option<PathBuf>,
    queries: &Receiver<Query>,
    publish: impl Fn(News),
) {
    let mut catalog = Catalog {
        client,
        publish: &publish,
        tasks: VecDeque::new(),
        kept: Keepsake::default(),
        pages: VecDeque::new(),
        file,
        fresh: false,
        written: None,
    };
    let Some(mut pending) = catalog.remember_last_time(queries) else {
        return;
    };
    loop {
        let query = if let Some(query) = pending.pop_front() {
            Some(query)
        } else if catalog.tasks.is_empty() {
            catalog.keep();
            match queries.recv() {
                Ok(query) => Some(query),
                Err(_) => return,
            }
        } else {
            match queries.try_recv() {
                Ok(query) => Some(query),
                Err(TryRecvError::Empty) => None,
                Err(TryRecvError::Disconnected) => return,
            }
        };
        pending.extend(queries.try_iter());
        if query.as_ref().is_some_and(Query::is_visit) && pending.iter().any(Query::is_visit) {
            continue;
        }
        let outcome = match query {
            Some(query) => catalog.answer(query),
            None => catalog.work(),
        };
        if let Err(error) = outcome {
            publish(News::Failure(error.to_string()));
        }
    }
}

struct Catalog<'a, P> {
    client: &'a Client,
    publish: &'a P,
    tasks: VecDeque<Task>,
    kept: Keepsake,
    pages: VecDeque<(String, Page)>,
    file: Option<PathBuf>,
    fresh: bool,
    written: Option<Instant>,
}

impl<P: Fn(News)> Catalog<'_, P> {
    fn remember_last_time(&mut self, queries: &Receiver<Query>) -> Option<VecDeque<Query>> {
        if let Some(kept) = self.file.as_deref().and_then(Keepsake::load) {
            self.remind(kept);
        }
        let mut held = VecDeque::new();
        loop {
            match queries.recv().ok()? {
                Query::Welcome => {
                    held.push_front(Query::Welcome);
                    return Some(held);
                }
                Query::Forget => self.forget(),
                query if query.is_visit() => {
                    if let Query::Open(uri) = &query
                        && let Some(page) = self.recall(uri).cloned()
                    {
                        (self.publish)(News::Page(Box::new(page)));
                    }
                    held.retain(|query| !Query::is_visit(query));
                    held.push_back(query);
                }
                query => held.push_back(query),
            }
        }
    }

    fn remind(&mut self, mut kept: Keepsake) {
        self.pages = std::mem::take(&mut kept.pages).into();
        self.kept = kept;
        let kept = self.kept.clone();
        let complete = !kept.shelves.is_empty();
        (self.publish)(News::User {
            user: kept.user,
            avatar: kept.avatar,
        });
        (self.publish)(News::Library(kept.library));
        (self.publish)(News::Entities(kept.entities));
        for shelf in kept.shelves {
            (self.publish)(News::Shelf(shelf));
        }
        if complete {
            (self.publish)(News::HomeComplete);
        }
    }

    fn keep(&mut self) {
        let rested = self
            .written
            .is_none_or(|written| written.elapsed() > KEEP_INTERVAL);
        let Some(file) = self.file.as_ref().filter(|_| self.fresh && rested) else {
            return;
        };
        let mut songs = 0;
        let pages: Vec<(String, Page)> = self
            .pages
            .iter()
            .rev()
            .take(KEPT_PAGES)
            .take_while(|(_, page)| {
                songs += page.songs.len();
                songs <= KEPT_SONGS
            })
            .cloned()
            .collect();
        self.kept.pages = pages.into_iter().rev().collect();
        self.kept.save(file);
        self.kept.pages = Vec::new();
        self.fresh = false;
        self.written = Some(Instant::now());
    }

    fn forget(&mut self) {
        self.tasks.clear();
        self.pages.clear();
        self.kept = Keepsake::default();
        self.fresh = false;
        if let Some(file) = &self.file {
            let _ = std::fs::remove_file(file);
        }
    }

    fn release(&mut self, uri: String) {
        let _ = self.prepare(&uri);
        let alone = self.recall(&uri).is_some_and(|page| page.songs.len() == 1);
        if !alone || self.play(&uri).is_err() {
            (self.publish)(News::Release(uri));
        }
    }

    fn locate(
        &mut self,
        song: String,
        mut left: Vec<String>,
        mut holders: Vec<String>,
        mut failure: Option<ClientError>,
    ) -> CatalogResult {
        let Some(playlist) = left.pop() else {
            return match failure {
                Some(error) if holders.is_empty() => Err(error),
                _ => {
                    (self.publish)(News::Whereabouts {
                        song,
                        playlists: holders,
                    });
                    Ok(())
                }
            };
        };
        let held = |songs: &[Song]| songs.iter().any(|held| held.uri == song);
        let held = match self.recall(&playlist) {
            Some(page) => Ok(held(&page.songs)),
            None => self
                .client
                .playlist(&playlist)
                .map(|page| held(&page.songs)),
        };
        match held {
            Ok(true) => holders.push(playlist),
            Ok(false) => {}
            Err(error) => failure = Some(error),
        }
        self.tasks.push_back(Task::Locate {
            song,
            left,
            holders,
            failure,
        });
        Ok(())
    }

    fn answer(&mut self, query: Query) -> CatalogResult {
        match query {
            Query::Welcome => {
                self.tasks.clear();
                self.greet(WELCOME_ATTEMPTS);
                Ok(())
            }
            Query::Forget => {
                self.forget();
                Ok(())
            }
            Query::Glance(uris) => {
                let entities = self.lookup(&uris)?;
                (self.publish)(News::Entities(entities));
                Ok(())
            }
            Query::Release(uri) => {
                self.release(uri);
                Ok(())
            }
            Query::Open(uri) => {
                let outcome = self.open(&uri);
                self.report_page(uri, outcome);
                Ok(())
            }
            Query::Play(uri) => self.play(&uri),
            Query::Search(text) => {
                let outcome = self.search(&text);
                self.report_page(text, outcome);
                Ok(())
            }
            Query::About(uri) => self.about(&uri),
            Query::Describe(uris) => {
                let details = self.details(&uris)?;
                (self.publish)(News::QueueDetails(details));
                Ok(())
            }
            Query::Save { uri, saved } => {
                self.client.set_saved(&uri, saved)?;
                self.pages.retain(|(page, _)| !is_liked_songs(page));
                for song in self.pages.iter_mut().flat_map(|(_, page)| &mut page.songs) {
                    if song.uri == uri {
                        song.saved = saved;
                    }
                }
                for (page_uri, page) in &mut self.pages {
                    if *page_uri == uri {
                        page.saved = saved;
                    }
                }
                if ItemKind::of(&uri) != ItemKind::Track {
                    self.tasks.push_back(Task::Library);
                }
                (self.publish)(News::Saved { uri, saved });
                Ok(())
            }
            Query::SaveSongs { songs, saved } => {
                self.client.set_all_saved(&songs, saved)?;
                self.pages.retain(|(page, _)| !is_liked_songs(page));
                for song in self.pages.iter_mut().flat_map(|(_, page)| &mut page.songs) {
                    if songs.contains(&song.uri) {
                        song.saved = saved;
                    }
                }
                (self.publish)(News::SavedSongs { songs, saved });
                Ok(())
            }
            Query::Whereabouts { song, playlists } => {
                self.tasks
                    .retain(|task| !matches!(task, Task::Locate { .. }));
                self.tasks.push_back(Task::Locate {
                    song,
                    left: playlists,
                    holders: Vec::new(),
                    failure: None,
                });
                Ok(())
            }
            Query::Inspect(uri) => {
                let sheet = self.client.playlist_sheet(&uri)?;
                (self.publish)(News::Inspected { uri, sheet });
                Ok(())
            }
            query => self.change_playlist(query),
        }
    }

    fn change_playlist(&mut self, query: Query) -> CatalogResult {
        match query {
            Query::AddToPlaylist { playlist, content } => {
                self.add_to_playlist(&playlist, &content)?;
                self.tasks.push_front(Task::Refresh(playlist));
                match content.len() {
                    1 => self.announce("Ajouté à la playlist"),
                    count => self.announce(&format!("{count} titres ajoutés à la playlist")),
                }
                Ok(())
            }
            Query::RemoveFromPlaylist { playlist, songs } => {
                let outcome = self.client.remove_from_playlist(&playlist, &songs);
                self.tasks.push_front(Task::Refresh(playlist.clone()));
                outcome?;
                (self.publish)(News::Removed { playlist, songs });
                Ok(())
            }
            Query::PutBack {
                playlist,
                mut songs,
            } => {
                songs.sort_unstable();
                let restored = songs
                    .iter()
                    .take_while(|(position, song)| {
                        self.client.put_back(&playlist, *position, song).is_ok()
                    })
                    .count();
                self.tasks.push_front(Task::Refresh(playlist.clone()));
                songs.drain(..restored);
                if !songs.is_empty() {
                    (self.publish)(News::StillRemoved { playlist, songs });
                    return Ok(());
                }
                self.announce("Remis à sa place");
                Ok(())
            }
            Query::Move {
                playlist,
                song,
                from,
                to,
            } => {
                let outcome = self.client.move_in_playlist(&playlist, &song, from, to);
                if outcome.is_err()
                    && let Some(page) = self.recall(&playlist).cloned()
                {
                    self.show_page(&playlist, page);
                }
                self.tasks.push_front(Task::Refresh(playlist));
                Ok(outcome?)
            }
            Query::Update { playlist, change } => {
                self.client.update_playlist(&playlist, &change)?;
                self.tasks.push_front(Task::Refresh(playlist.clone()));
                self.tasks.push_front(Task::Library);
                (self.publish)(News::Edited { playlist, change });
                self.announce("Playlist modifiée");
                Ok(())
            }
            Query::CreatePlaylist { name, content } => {
                let playlist = self.client.create_playlist(&name)?;
                self.tasks.push_front(Task::Library);
                match playlist {
                    Some(playlist) if content.is_empty() => {
                        (self.publish)(News::Created(playlist));
                    }
                    Some(playlist) => self.add_to_playlist(&playlist, &content)?,
                    None => {}
                }
                self.announce("Playlist créée");
                Ok(())
            }
            _ => Ok(()),
        }
    }

    fn announce(&self, notice: &str) {
        (self.publish)(News::Notice(notice.to_owned()));
    }

    fn add_to_playlist(&self, playlist: &str, content: &[String]) -> CatalogResult {
        let uri = match content {
            [uri] if ItemKind::of(uri) != ItemKind::Track => uri,
            songs => {
                let songs: Vec<&str> = songs.iter().map(String::as_str).collect();
                return self.client.add_to_playlist(playlist, &songs);
            }
        };
        let songs = self.client.playlist(uri)?.songs;
        let songs: Vec<&str> = songs.iter().map(|song| song.uri.as_str()).collect();
        self.client.add_to_playlist(playlist, &songs)
    }

    fn work(&mut self) -> CatalogResult {
        match self.tasks.pop_front() {
            Some(Task::Library) => {
                let library = self.client.library()?;
                self.show_library(library);
                Ok(())
            }
            Some(Task::Welcome { attempts }) => {
                thread::sleep(WELCOME_DELAY);
                self.greet(attempts);
                Ok(())
            }
            Some(Task::LibraryEntities(uris)) => {
                let entities = self.lookup(&uris)?;
                self.kept.learn(&entities);
                self.fresh = true;
                (self.publish)(News::Entities(entities));
                Ok(())
            }
            Some(Task::Refresh(uri)) => self.refresh(&uri),
            Some(Task::Locate {
                song,
                left,
                holders,
                failure,
            }) => self.locate(song, left, holders, failure),
            Some(Task::Prepare(uri)) => {
                let _ = self.prepare(&uri);
                Ok(())
            }
            Some(Task::MadeForYou) => self.load_made_for_you(),
            Some(Task::Radios(artists, found)) => {
                self.load_radio(artists, found);
                Ok(())
            }
            Some(Task::Podcasts) => {
                let outcome = self.load_podcasts();
                (self.publish)(News::HomeComplete);
                outcome
            }
            Some(Task::PageSongs { page, uris }) => self.describe_page(page, &uris),
            Some(Task::SearchSongs { text, uris }) => {
                let details = self.details(&uris)?;
                (self.publish)(News::Songs {
                    page: text,
                    details,
                });
                Ok(())
            }
            None => Ok(()),
        }
    }

    fn greet(&mut self, attempts: u32) {
        let Err(error) = self.welcome() else {
            return;
        };
        if attempts > 1 {
            self.tasks.push_back(Task::Welcome {
                attempts: attempts - 1,
            });
        } else {
            (self.publish)(News::Failure(error.to_string()));
        }
    }

    fn report_page(&self, place: String, outcome: CatalogResult) {
        if let Err(error) = outcome {
            (self.publish)(News::PageFailure {
                place,
                message: error.to_string(),
            });
        }
    }

    fn welcome(&mut self) -> CatalogResult {
        let client = self.client;
        let (user, library) = thread::scope(|scope| {
            let library = scope.spawn(|| client.library());
            (client.user(), join(library))
        });
        let user = user?;
        let avatar = self
            .client
            .lookup(&[&user.uri()])
            .ok()
            .and_then(|entities| entities.into_iter().next())
            .and_then(|entity| entity.image_url);
        self.kept.user = user.clone();
        self.kept.avatar.clone_from(&avatar);
        self.fresh = true;
        (self.publish)(News::User { user, avatar });
        let library = library?;
        let pages: Vec<String> = library
            .iter()
            .map(|item| item.uri.clone())
            .take(PREPARED_PAGES)
            .collect();
        let artists = self.show_library(library);
        self.tasks.push_back(Task::MadeForYou);
        self.tasks.push_back(Task::Radios(artists, Vec::new()));
        self.tasks.push_back(Task::Podcasts);
        self.tasks.extend(pages.into_iter().map(Task::Prepare));
        Ok(())
    }

    fn show_library(&mut self, library: Vec<LibraryItem>) -> VecDeque<String> {
        let uris: Vec<String> = library.iter().map(|item| item.uri.clone()).collect();
        let artists = library
            .iter()
            .filter(|item| ItemKind::of(&item.uri) == ItemKind::Artist)
            .map(|item| item.name.clone())
            .take(RADIO_ARTISTS)
            .collect();
        self.kept.library.clone_from(&library);
        self.fresh = true;
        (self.publish)(News::Library(library));
        for batch in uris.chunks(SONG_BATCH).rev() {
            self.tasks.push_front(Task::LibraryEntities(batch.to_vec()));
        }
        artists
    }

    fn load_made_for_you(&mut self) -> CatalogResult {
        let mut cards = self.editorial("Daily Mix", SHELF_LIMIT)?;
        cards.sort_by(|left, right| left.name.cmp(&right.name));
        for title in ["Découvertes de la semaine", "Radar des sorties"] {
            let found = self.editorial(title, 3)?;
            cards.extend(found.into_iter().find(|card| card.name == title));
        }
        let uris: Vec<String> = cards.iter().map(|card| card.uri.clone()).collect();
        let descriptions: HashMap<String, String> = self
            .lookup(&uris)?
            .into_iter()
            .map(|entity| (entity.uri, entity.description))
            .collect();
        for card in &mut cards {
            if let Some(description) = descriptions.get(&card.uri) {
                card.author.clone_from(description);
            }
        }
        self.shelf(ShelfSlot::MadeForYou, cards);
        Ok(())
    }

    fn editorial(&self, text: &str, limit: usize) -> CatalogResult<Vec<Match>> {
        let page = self.client.search(text, SearchKind::Playlists, limit)?;
        Ok(page
            .playlists
            .into_iter()
            .filter(|playlist| playlist.author == EDITOR)
            .collect())
    }

    fn load_radio(&mut self, mut artists: VecDeque<String>, mut found: Vec<Match>) {
        let Some(artist) = artists.pop_front() else {
            self.shelf(ShelfSlot::Radios, found);
            return;
        };
        let page = self
            .client
            .search(&artist, SearchKind::Artists, SHELF_LIMIT)
            .unwrap_or_default();
        let radio = page
            .top_recommendations
            .playlists
            .into_iter()
            .find(|playlist| playlist.name.starts_with("Radio "));
        found.extend(radio);
        self.tasks.push_back(Task::Radios(artists, found));
    }

    fn load_podcasts(&mut self) -> CatalogResult {
        let page = self
            .client
            .search("podcast", SearchKind::Shows, SHELF_LIMIT)?;
        self.shelf(ShelfSlot::Podcasts, page.shows);
        Ok(())
    }

    fn shelf(&mut self, slot: ShelfSlot, cards: Vec<Match>) {
        if !cards.is_empty() {
            let filled = Shelf { slot, cards };
            self.kept.put(&filled);
            self.fresh = true;
            (self.publish)(News::Shelf(filled));
        }
    }

    fn open(&mut self, uri: &str) -> CatalogResult {
        self.forget_page_tasks();
        if let Some(page) = self.recall(uri).cloned() {
            self.show_page(uri, page);
            self.tasks.push_back(Task::Refresh(uri.to_owned()));
            return Ok(());
        }
        let Some(page) = self.fetch_page(uri)? else {
            (self.publish)(News::PageFailure {
                place: uri.to_owned(),
                message: "Cette page n’est pas disponible".to_owned(),
            });
            return Ok(());
        };
        self.remember(uri, page.clone());
        self.show_page(uri, page);
        Ok(())
    }

    fn fetch_page(&self, uri: &str) -> CatalogResult<Option<Page>> {
        if ItemKind::of(uri) == ItemKind::Artist {
            self.artist_page(uri)
        } else {
            self.collection_page(uri)
        }
    }

    fn remember(&mut self, uri: &str, page: Page) {
        self.pages.retain(|(known, _)| known != uri);
        self.pages.push_back((uri.to_owned(), page));
        self.fresh = true;
        let songs = |pages: &VecDeque<(String, Page)>| -> usize {
            pages.iter().map(|(_, page)| page.songs.len()).sum()
        };
        while self.pages.len() > REMEMBERED_PAGES
            || (self.pages.len() > 1 && songs(&self.pages) > REMEMBERED_SONGS)
        {
            self.pages.pop_front();
        }
    }

    fn recall(&self, uri: &str) -> Option<&Page> {
        self.pages
            .iter()
            .find(|(known, _)| known == uri)
            .map(|(_, page)| page)
    }

    fn prepare(&mut self, uri: &str) -> CatalogResult {
        if self.recall(uri).is_none()
            && let Some(page) = self.fetch_page(uri)?
        {
            self.remember(uri, page);
        }
        Ok(())
    }

    fn refresh(&mut self, uri: &str) -> CatalogResult {
        let Some(mut page) = self.fetch_page(uri)? else {
            return Ok(());
        };
        if let Some(known) = self.recall(uri) {
            let same_songs = known
                .songs
                .iter()
                .map(|song| &song.uri)
                .eq(page.songs.iter().map(|song| &song.uri));
            let same_sheet = known.entity.name == page.entity.name
                && known.entity.description == page.entity.description
                && known.entity.image_url == page.entity.image_url;
            if same_songs && same_sheet && known.saved == page.saved {
                return Ok(());
            }
            let described: HashMap<&str, &Song> = known
                .songs
                .iter()
                .map(|song| (song.uri.as_str(), song))
                .collect();
            for song in &mut page.songs {
                if let Some(&known) = described.get(song.uri.as_str()) {
                    song.clone_from(known);
                }
            }
        }
        self.remember(uri, page.clone());
        self.show_page(uri, page);
        Ok(())
    }

    fn play(&mut self, uri: &str) -> CatalogResult {
        self.prepare(uri)?;
        if let Some(page) = self.recall(uri).filter(|page| !page.songs.is_empty()) {
            (self.publish)(News::Play {
                songs: Arc::from(page.songs.as_slice()),
                context: page.entity.name.clone(),
                uri: uri.to_owned(),
            });
        }
        Ok(())
    }

    fn show_page(&mut self, uri: &str, page: Page) {
        let unknown: Vec<String> = page
            .songs
            .iter()
            .filter(|song| song.details.is_none())
            .map(|song| song.uri.clone())
            .collect();
        (self.publish)(News::Page(Box::new(page)));
        for batch in unknown.chunks(SONG_BATCH).rev() {
            self.tasks.push_front(Task::PageSongs {
                page: uri.to_owned(),
                uris: batch.to_vec(),
            });
        }
    }

    fn collection_page(&self, uri: &str) -> CatalogResult<Option<Page>> {
        let client = self.client;
        let known = if is_liked_songs(uri) {
            "spotify:collection:tracks"
        } else {
            uri
        };
        let names = [known];
        let (playlist, entities, saved) = thread::scope(|scope| {
            let playlist = scope.spawn(|| client.playlist(uri));
            let entities = scope.spawn(|| client.lookup(&names));
            let saved = if is_liked_songs(uri) {
                Ok(false)
            } else {
                client.is_saved(uri)
            };
            (join(playlist), join(entities), saved)
        });
        let Some(mut entity) = entities?.into_iter().next() else {
            return Ok(None);
        };
        uri.clone_into(&mut entity.uri);
        let playlist = playlist?;
        if let Some(sheet) = playlist.sheet {
            entity.name = sheet.name;
            entity.description = sheet.description;
        }
        Ok(Some(Page {
            kind: ItemKind::of(uri),
            entity,
            songs: playlist.songs,
            saved: saved?,
            albums: Vec::new(),
            playlists: Vec::new(),
        }))
    }

    fn artist_page(&self, uri: &str) -> CatalogResult<Option<Page>> {
        let client = self.client;
        let Some(entity) = client.lookup(&[uri])?.into_iter().next() else {
            return Ok(None);
        };
        let exact = format!("artist:\"{}\"", entity.name);
        let name = entity.name.clone();
        let mine = |artists: &[String]| artists.contains(&name);
        let (songs, albums, related, saved) = thread::scope(|scope| {
            let find = |text, kind, limit| move || client.search(text, kind, limit);
            let songs = scope.spawn(find(&exact, SearchKind::Songs, SEARCH_LIMIT));
            let albums = scope.spawn(|| {
                let mut albums = client
                    .search(&exact, SearchKind::Albums, SEARCH_LIMIT)?
                    .albums;
                albums.retain(|album| mine(&album.artists));
                date_releases(client, &mut albums);
                Ok::<_, ClientError>(albums)
            });
            let related = scope.spawn(find(&name, SearchKind::Artists, SHELF_LIMIT));
            let saved = client.is_saved(uri);
            (join(songs), join(albums), join(related), saved)
        });
        let mut songs = songs?.tracks;
        songs.retain(|song| mine(&song.artists));
        Ok(Some(Page {
            kind: ItemKind::Artist,
            saved: saved?,
            songs,
            albums: albums?,
            playlists: related?.top_recommendations.playlists,
            entity,
        }))
    }

    fn describe_page(&mut self, page: String, uris: &[String]) -> CatalogResult {
        let details = self.details(uris)?;
        if let Some((_, cached)) = self.pages.iter_mut().find(|(uri, _)| *uri == page) {
            details.apply(&mut cached.songs);
        }
        (self.publish)(News::Songs { page, details });
        Ok(())
    }

    fn search(&mut self, text: &str) -> CatalogResult {
        self.forget_page_tasks();
        let mut page = self
            .client
            .search(text, SearchKind::Everything, SEARCH_LIMIT)?;
        if page.tracks.len() < SHELF_LIMIT {
            page.tracks = self
                .client
                .search(text, SearchKind::Songs, SEARCH_LIMIT)?
                .tracks;
        }
        let uris: Vec<String> = page.tracks.iter().map(|song| song.uri.clone()).collect();
        (self.publish)(News::Results(Box::new(Results {
            text: text.to_owned(),
            page,
        })));
        for batch in uris.chunks(SONG_BATCH).rev() {
            self.tasks.push_front(Task::SearchSongs {
                text: text.to_owned(),
                uris: batch.to_vec(),
            });
        }
        Ok(())
    }

    fn about(&self, uri: &str) -> CatalogResult {
        if let Some(entity) = self.client.lookup(&[uri])?.into_iter().next() {
            let followed = self.client.is_saved(uri)?;
            (self.publish)(News::About(Box::new(Artist { entity, followed })));
        }
        Ok(())
    }

    fn details(&self, uris: &[String]) -> CatalogResult<Details> {
        let client = self.client;
        let borrowed: Vec<&str> = uris.iter().map(String::as_str).collect();
        let (entities, saved) = thread::scope(|scope| {
            let entities = scope.spawn(|| client.lookup(&borrowed));
            let saved = client.are_saved(&borrowed);
            (join(entities), saved)
        });
        let saved: HashMap<&str, bool> = borrowed.iter().copied().zip(saved?).collect();
        let entities = entities?;
        let saved = entities
            .iter()
            .map(|entity| saved.get(entity.uri.as_str()).copied().unwrap_or_default())
            .collect();
        Ok(Details { entities, saved })
    }

    fn lookup(&self, uris: &[String]) -> CatalogResult<Vec<Entity>> {
        let borrowed: Vec<&str> = uris.iter().map(String::as_str).collect();
        self.client.lookup(&borrowed)
    }

    fn forget_page_tasks(&mut self) {
        self.tasks.retain(|task| {
            !matches!(
                task,
                Task::PageSongs { .. } | Task::SearchSongs { .. } | Task::Refresh(_)
            )
        });
    }
}

fn date_releases(client: &Client, releases: &mut [Match]) {
    let uris: Vec<&str> = releases
        .iter()
        .map(|release| release.uri.as_str())
        .collect();
    let Ok(entities) = client.lookup(&uris) else {
        return;
    };
    for release in releases.iter_mut() {
        if let Some(entity) = entities.iter().find(|entity| entity.uri == release.uri) {
            release.describe(entity);
        }
    }
    releases.sort_by_key(|release| Reverse(release.released()));
}
