use std::fmt;
use std::io::{self, Read};
use std::panic::resume_unwind;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::thread::{self, ScopedJoinHandle};
use std::time::{Duration, Instant};

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use super::model::{
    ContainsPage, Current, DevicesPage, Entity, LibraryItem, LibraryPage, LookupPage, NowPlaying,
    Playlist, PlaylistChange, PlaylistPage, PlaylistSheet, Provider, QueuePage, SearchPage, Song,
    Stage, User,
};
use crate::host;

const LIBRARY_PAGE: usize = 100;
const PLAYLIST_PAGE: usize = 200;
const LOOKUP_BATCH: usize = 40;
const ENTITY_FIELDS: &str =
    "duration,content_ratings,release_date,copyright,monthly_listeners,is_verified";
const PARALLEL_CALLS: usize = 5;
const CALL_TIMEOUT: Duration = Duration::from_secs(20);

#[derive(Debug)]
pub enum ClientError {
    Launch(io::Error),
    Refused(String),
    Format(serde_json::Error),
    TimedOut,
    Outdated,
}

impl fmt::Display for ClientError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Launch(error) => write!(formatter, "outil Spotify introuvable : {error}"),
            Self::Refused(message) => write!(formatter, "Spotify a refusé : {message}"),
            Self::TimedOut => formatter.write_str("Spotify ne répond pas"),
            Self::Outdated => formatter.write_str("La playlist a changé entre-temps, réessaie"),
            Self::Format(error) => write!(formatter, "réponse Spotify illisible : {error}"),
        }
    }
}

impl std::error::Error for ClientError {}

pub type Result<T> = std::result::Result<T, ClientError>;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Repeat {
    #[default]
    Off,
    Context,
    Track,
}

impl Repeat {
    pub fn cycled(self) -> Self {
        match self {
            Self::Off => Self::Context,
            Self::Context => Self::Track,
            Self::Track => Self::Off,
        }
    }

    fn argument(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Context => "context",
            Self::Track => "track",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SearchKind {
    Everything,
    Songs,
    Artists,
    Albums,
    Playlists,
    Shows,
}

impl SearchKind {
    fn argument(self) -> Option<&'static str> {
        match self {
            Self::Everything => None,
            Self::Songs => Some("track"),
            Self::Artists => Some("artist"),
            Self::Albums => Some("album"),
            Self::Playlists => Some("playlist"),
            Self::Shows => Some("show"),
        }
    }
}

#[derive(Clone)]
pub struct Client {
    executable: PathBuf,
}

impl Client {
    pub fn new(executable: PathBuf) -> Self {
        Self { executable }
    }

    pub fn is_logged_in(&self) -> Result<bool> {
        self.run(&["status"])
            .map(|output| output.contains("Logged in: Yes"))
    }

    pub fn user(&self) -> Result<User> {
        self.query(&["me"])
    }

    pub fn library(&self) -> Result<Vec<LibraryItem>> {
        let mut items = Vec::new();
        loop {
            let offset = items.len().to_string();
            let limit = LIBRARY_PAGE.to_string();
            let page: LibraryPage =
                self.query(&["library", "list", "--limit", &limit, "--offset", &offset])?;
            let received = page.items.len();
            items.extend(page.items);
            if !page.has_more || received == 0 {
                return Ok(items);
            }
        }
    }

    pub fn playlist(&self, uri: &str) -> Result<Playlist> {
        let first = self.playlist_page(uri, 0)?;
        let sheet = first.sheet.filter(|_| first.owned);
        let mut songs = first.tracks;
        if songs.is_empty() || songs.len() >= first.track_count {
            return Ok(Playlist { sheet, songs });
        }
        let offsets: Vec<usize> = (songs.len()..first.track_count)
            .step_by(PLAYLIST_PAGE)
            .collect();
        for group in offsets.chunks(PARALLEL_CALLS) {
            let pages: Vec<Result<PlaylistPage>> = thread::scope(|scope| {
                let calls: Vec<_> = group
                    .iter()
                    .map(|&offset| scope.spawn(move || self.playlist_page(uri, offset)))
                    .collect();
                calls.into_iter().map(join).collect()
            });
            for page in pages {
                songs.extend(page?.tracks);
            }
        }
        Ok(Playlist { sheet, songs })
    }

    fn playlist_page(&self, uri: &str, offset: usize) -> Result<PlaylistPage> {
        self.playlist_part(uri, offset, PLAYLIST_PAGE)
    }

    fn playlist_part<T: DeserializeOwned>(
        &self,
        uri: &str,
        offset: usize,
        limit: usize,
    ) -> Result<T> {
        self.query(&[
            "playlist",
            "get",
            uri,
            "--limit",
            &limit.to_string(),
            "--offset",
            &offset.to_string(),
        ])
    }

    pub fn playlist_sheet(&self, uri: &str) -> Result<PlaylistSheet> {
        self.playlist_part(uri, 0, 1)
    }

    pub fn update_playlist(&self, uri: &str, change: &PlaylistChange) -> Result<()> {
        let picture = change
            .picture
            .as_ref()
            .map(|path| path.to_string_lossy().into_owned());
        let mut arguments = vec!["playlist", "update", uri];
        for (flag, value) in [
            ("--name", &change.name),
            ("--description", &change.description),
            ("--image-file", &picture),
        ] {
            if let Some(value) = value {
                arguments.extend([flag, value.as_str()]);
            }
        }
        match change.public {
            Some(true) => arguments.push("--public"),
            Some(false) => arguments.push("--private"),
            None => {}
        }
        self.send(&arguments)
    }

    pub fn remove_from_playlist(&self, playlist: &str, songs: &[(usize, String)]) -> Result<()> {
        let unchanged = if let [(position, uri)] = songs {
            let page: PlaylistPage = self.playlist_part(playlist, *position, 1)?;
            page.tracks.first().is_some_and(|found| found.uri == *uri)
        } else {
            let current = self.playlist(playlist)?.songs;
            songs.iter().all(|(position, uri)| {
                current
                    .get(*position)
                    .is_some_and(|found| found.uri == *uri)
            })
        };
        if !unchanged {
            return Err(ClientError::Outdated);
        }
        let positions: Vec<String> = songs
            .iter()
            .map(|(position, _)| position.to_string())
            .collect();
        self.send(&[
            "playlist",
            "remove",
            playlist,
            "--positions",
            &positions.join(","),
        ])
    }

    pub fn move_in_playlist(
        &self,
        playlist: &str,
        song: &str,
        from: usize,
        to: usize,
    ) -> Result<()> {
        let page: PlaylistPage = self.playlist_part(playlist, from, 1)?;
        if page.tracks.first().is_none_or(|found| found.uri != song) {
            return Err(ClientError::Outdated);
        }
        let (place, leftover) = if to > from {
            (to + 1, from)
        } else {
            (to, from + 1)
        };
        self.put_back(playlist, place, song)?;
        self.remove_from_playlist(playlist, &[(leftover, song.to_owned())])
    }

    pub fn put_back(&self, playlist: &str, position: usize, song: &str) -> Result<()> {
        self.send(&[
            "playlist",
            "add",
            playlist,
            song,
            "--position",
            &position.to_string(),
        ])
    }

    pub fn search(&self, text: &str, kind: SearchKind, limit: usize) -> Result<SearchPage> {
        let limit = limit.to_string();
        let text = text.trim_start_matches('-');
        let mut arguments = vec!["search", text, "--limit", &limit];
        if let Some(kind) = kind.argument() {
            arguments.extend_from_slice(&["--type", kind]);
        }
        self.query(&arguments)
    }

    pub fn queue(&self) -> Result<Vec<Song>> {
        self.query::<QueuePage>(&["queue", "list"])
            .map(|page| page.next_tracks.into_iter().map(Song::from).collect())
    }

    pub fn current(&self) -> Result<Option<Current>> {
        self.query::<NowPlaying>(&["now-playing"])
            .map(|page| page.currently_playing)
    }

    pub fn lookup(&self, uris: &[&str]) -> Result<Vec<Entity>> {
        let mut entities = Vec::with_capacity(uris.len());
        for batch in uris.chunks(LOOKUP_BATCH) {
            let mut arguments = vec!["lookup"];
            arguments.extend_from_slice(batch);
            arguments.extend_from_slice(&["--fields", ENTITY_FIELDS]);
            entities.extend(self.query::<LookupPage>(&arguments)?.entities);
        }
        Ok(entities)
    }

    pub fn are_saved(&self, uris: &[&str]) -> Result<Vec<bool>> {
        if uris.is_empty() {
            return Ok(Vec::new());
        }
        let mut arguments = vec!["library", "contains"];
        arguments.extend_from_slice(uris);
        let page: ContainsPage = self.query(&arguments)?;
        Ok(uris
            .iter()
            .map(|&uri| page.contains.get(uri).copied().unwrap_or_default())
            .collect())
    }

    pub fn is_saved(&self, uri: &str) -> Result<bool> {
        self.are_saved(&[uri])
            .map(|saved| saved.first().copied().unwrap_or_default())
    }

    pub fn stage(&self) -> Result<Stage> {
        self.query::<DevicesPage>(&["devices", "list"])
            .map(DevicesPage::stage)
    }

    pub fn transfer(&self, outlet: &str) -> Result<()> {
        self.send(&["devices", "transfer", outlet])
    }

    pub fn set_saved(&self, uri: &str, saved: bool) -> Result<()> {
        let action = if saved { "add" } else { "remove" };
        self.send(&["library", action, uri])
    }

    pub fn set_all_saved(&self, songs: &[String], saved: bool) -> Result<()> {
        let action = if saved { "add" } else { "remove" };
        for batch in songs.chunks(LOOKUP_BATCH) {
            let mut arguments = vec!["library", action];
            arguments.extend(batch.iter().map(String::as_str));
            self.send(&arguments)?;
        }
        Ok(())
    }

    pub fn add_to_playlist(&self, playlist: &str, songs: &[&str]) -> Result<()> {
        for batch in songs.chunks(LOOKUP_BATCH) {
            let mut arguments = vec!["playlist", "add", playlist];
            arguments.extend_from_slice(batch);
            self.send(&arguments)?;
        }
        Ok(())
    }

    pub fn create_playlist(&self, name: &str) -> Result<Option<String>> {
        self.run(&["playlist", "create", name, "--format", "json"])
            .map(|output| created_playlist(&output))
    }

    pub fn play(&self, uri: &str) -> Result<()> {
        self.send(&["play", uri])
    }

    pub fn resume(&self) -> Result<()> {
        self.send(&["resume"])
    }

    pub fn pause(&self) -> Result<()> {
        self.send(&["pause"])
    }

    pub fn next(&self) -> Result<()> {
        self.send(&["next"])
    }

    pub fn previous(&self) -> Result<()> {
        self.send(&["previous"])
    }

    pub fn enqueue(&self, uri: &str) -> Result<()> {
        self.send(&["queue", "add", uri])
    }

    pub fn dequeue(&self, uri: &str) -> Result<()> {
        let page: QueuePage = self.query(&["queue", "list"])?;
        let position = page
            .next_tracks
            .iter()
            .position(|song| song.provider == Provider::Queue && song.uri == uri);
        position.map_or(Ok(()), |position| {
            self.send(&["queue", "remove", &position.to_string()])
        })
    }

    pub fn withdraw(&self, rank: usize, uri: &str) -> Result<()> {
        if self.queue()?.get(rank).is_none_or(|song| song.uri != uri) {
            return Err(ClientError::Outdated);
        }
        self.send(&["queue", "remove", &rank.to_string()])
    }

    pub fn seek(&self, position_ms: u64) -> Result<()> {
        self.send(&["seek", &position_ms.to_string()])
    }

    pub fn set_volume(&self, level: f32) -> Result<()> {
        self.send(&["volume", &format!("{:.2}", level.clamp(0.0, 1.0))])
    }

    pub fn set_volume_of(&self, outlet: &str, level: f32) -> Result<()> {
        let level = format!("{:.2}", level.clamp(0.0, 1.0));
        self.send(&["devices", "volume", &level, outlet])
    }

    pub fn set_shuffle(&self, enabled: bool) -> Result<()> {
        self.send(&["shuffle", if enabled { "on" } else { "off" }])
    }

    pub fn set_repeat(&self, repeat: Repeat) -> Result<()> {
        self.send(&["repeat", repeat.argument()])
    }

    fn query<T: DeserializeOwned>(&self, arguments: &[&str]) -> Result<T> {
        let mut arguments = arguments.to_vec();
        arguments.extend_from_slice(&["--format", "json"]);
        let output = self.run(&arguments)?;
        serde_json::from_str(&output).map_err(ClientError::Format)
    }

    fn send(&self, arguments: &[&str]) -> Result<()> {
        self.run(arguments).map(drop)
    }

    fn run(&self, arguments: &[&str]) -> Result<String> {
        let mut command = host::client(&self.executable);
        command.args(arguments);
        let output = finish(command)?;
        let text = String::from_utf8_lossy(&output.stdout).into_owned();
        if output.status.success() {
            return Ok(text);
        }
        let details = String::from_utf8_lossy(&output.stderr);
        let message = details
            .lines()
            .chain(text.lines())
            .find(|line| !line.trim().is_empty());
        Err(ClientError::Refused(
            message.unwrap_or("raison inconnue").trim().to_owned(),
        ))
    }
}

fn created_playlist(output: &str) -> Option<String> {
    const PREFIX: &str = "spotify:playlist:";
    let (_, rest) = output.rsplit_once(PREFIX)?;
    let id: String = rest
        .chars()
        .take_while(char::is_ascii_alphanumeric)
        .collect();
    (!id.is_empty()).then(|| format!("{PREFIX}{id}"))
}

fn finish(mut command: Command) -> Result<Output> {
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(ClientError::Launch)?;
    let deadline = Instant::now() + CALL_TIMEOUT;
    let (output, errors) = (drain(child.stdout.take()), drain(child.stderr.take()));
    let collect = |pipe: Receiver<Vec<u8>>| {
        pipe.recv_timeout(deadline.saturating_duration_since(Instant::now()))
    };
    let (Ok(stdout), Ok(stderr)) = (collect(output), collect(errors)) else {
        let _ = child.kill();
        let _ = child.wait();
        return Err(ClientError::TimedOut);
    };
    let status = child.wait().map_err(ClientError::Launch)?;
    Ok(Output {
        status,
        stdout,
        stderr,
    })
}

fn drain(pipe: Option<impl Read + Send + 'static>) -> Receiver<Vec<u8>> {
    let (finished, awaited) = mpsc::channel();
    thread::spawn(move || {
        let mut bytes = Vec::new();
        if let Some(mut pipe) = pipe {
            let _ = pipe.read_to_end(&mut bytes);
        }
        let _ = finished.send(bytes);
    });
    awaited
}

pub fn join<T>(handle: ScopedJoinHandle<'_, T>) -> T {
    handle.join().unwrap_or_else(|panic| resume_unwind(panic))
}

#[cfg(test)]
mod tests {
    use super::super::model::{Entity, ItemKind, LibraryPage, LookupPage, NowPlaying};
    use super::*;

    #[test]
    fn created_playlists_have_a_clean_address() {
        let expected = Some("spotify:playlist:aB1".to_owned());
        for output in [
            "Created: A  spotify:playlist:aB1\r\n",
            r#"{"uri":"spotify:playlist:aB1","name":"A"}"#,
        ] {
            assert_eq!(created_playlist(output), expected);
        }
        assert_eq!(created_playlist("Created"), None);
    }

    #[test]
    fn library_keeps_unknown_kinds() -> std::result::Result<(), serde_json::Error> {
        let page: LibraryPage = serde_json::from_str(
            r#"{"items":[{"uri":"spotify:playlist:a","name":"A","type":"playlist","artists":[]},{"uri":"spotify:venue:b","name":"B","type":"venue"}],"total":2,"has_more":false}"#,
        )?;
        let kinds: Vec<_> = page
            .items
            .iter()
            .map(|item| ItemKind::of(&item.uri))
            .collect();
        assert_eq!(kinds, [ItemKind::Playlist, ItemKind::Other]);
        Ok(())
    }

    #[test]
    fn songs_take_their_details_from_entities() -> std::result::Result<(), serde_json::Error> {
        let page: LookupPage = serde_json::from_str(
            r#"{"entities":[{"uri":"spotify:track:u","type":"Titre","name":"N","parent":{"name":"P","uri":"spotify:album:p"},"contributors":[{"name":"X","uri":"spotify:artist:x"},{"name":"Y","uri":"spotify:artist:y"}],"image_url":"https://i.scdn.co/image/i","metadata":[{"field":"duration","value":"138515"},{"field":"content_ratings","value":"CONTENT_RATING_EXPLICIT"}]}]}"#,
        )?;
        let entity: &Entity = &page.entities[0];
        let mut song = Song::default();
        song.describe(entity);
        assert_eq!(song.artists, ["X", "Y"]);
        assert_eq!(song.album, "P");
        let details = song.details.unwrap_or_default();
        assert_eq!(details.duration_ms, 138_515);
        assert!(details.explicit);
        assert_eq!(details.artist_uri.as_deref(), Some("spotify:artist:x"));
        Ok(())
    }

    #[test]
    fn only_shareable_things_have_a_web_link() {
        use super::super::model::web_link;
        assert_eq!(
            web_link("spotify:album:4aB").as_deref(),
            Some("https://open.spotify.com/album/4aB")
        );
        assert_eq!(web_link("spotify:user:me:collection"), None);
        assert_eq!(web_link("spotify:track:../x"), None);
        assert_eq!(web_link(""), None);
    }

    #[test]
    fn nothing_playing_is_accepted() -> std::result::Result<(), serde_json::Error> {
        let page: NowPlaying = serde_json::from_str(r#"{"currently_playing":null}"#)?;
        assert!(page.currently_playing.is_none());
        Ok(())
    }

    #[test]
    fn repeat_cycles_back() {
        assert_eq!(Repeat::Off.cycled().cycled().cycled(), Repeat::Off);
    }
}
