use std::collections::HashMap;
use std::path::PathBuf;

use serde::{Deserialize, Deserializer};

const IMAGE_HOST: &str = "https://i.scdn.co/image/";
const WEB_PLAYER: &str = "https://open.spotify.com/";
const MOSAIC_HOST: &str = "https://mosaic.scdn.co/300/";
const VOLUME_SCALE: f32 = 100.0;
const UNNAMED: &str = "un autre appareil";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ItemKind {
    Playlist,
    Album,
    Artist,
    Show,
    Track,
    #[default]
    Other,
}

impl ItemKind {
    pub fn of(uri: &str) -> Self {
        if is_liked_songs(uri) {
            return Self::Playlist;
        }
        match uri.split(':').nth(1) {
            Some("playlist") => Self::Playlist,
            Some("album") => Self::Album,
            Some("artist") => Self::Artist,
            Some("show") => Self::Show,
            Some("track" | "episode") => Self::Track,
            _ => Self::Other,
        }
    }
}

pub fn web_link(uri: &str) -> Option<String> {
    let mut parts = uri.strip_prefix("spotify:")?.split(':');
    let (kind, identifier) = (parts.next()?, parts.next()?);
    let shareable = matches!(
        kind,
        "track" | "episode" | "album" | "artist" | "playlist" | "show"
    );
    let plain =
        !identifier.is_empty() && identifier.bytes().all(|byte| byte.is_ascii_alphanumeric());
    (shareable && plain && parts.next().is_none())
        .then(|| format!("{WEB_PLAYER}{kind}/{identifier}"))
}

pub fn liked_songs(user: &str) -> String {
    format!("{user}:collection")
}

pub fn is_liked_songs(uri: &str) -> bool {
    uri.starts_with("spotify:user:") && uri.ends_with(":collection")
}

pub fn image_url(raw: &str) -> Option<String> {
    if let Some(identifier) = raw.strip_prefix("spotify:image:") {
        return Some(format!("{IMAGE_HOST}{identifier}"));
    }
    if let Some(parts) = raw.strip_prefix("spotify:mosaic:") {
        return Some(format!("{MOSAIC_HOST}{}", parts.replace(':', "")));
    }
    raw.starts_with("https://").then(|| raw.to_owned())
}

fn image<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<String>, D::Error> {
    let raw = Option::<String>::deserialize(deserializer)?;
    Ok(raw.as_deref().and_then(image_url))
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct User {
    pub username: String,
    #[serde(default)]
    pub display_name: String,
    #[serde(default)]
    pub country: String,
    #[serde(default)]
    pub product: String,
}

impl User {
    pub fn uri(&self) -> String {
        format!("spotify:user:{}", self.username)
    }
}

#[derive(Clone, Debug, Deserialize)]
pub struct LibraryItem {
    pub uri: String,
    pub name: String,
    #[serde(default)]
    pub artists: Vec<String>,
}

#[derive(Deserialize)]
pub(super) struct LibraryPage {
    pub items: Vec<LibraryItem>,
    #[serde(default)]
    pub has_more: bool,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct Song {
    pub uri: String,
    pub name: String,
    #[serde(default)]
    pub artists: Vec<String>,
    #[serde(default, alias = "show_name")]
    pub album: String,
    #[serde(default, rename = "image", deserialize_with = "image")]
    pub cover: Option<String>,
    #[serde(skip)]
    pub details: Option<SongDetails>,
    #[serde(skip)]
    pub saved: bool,
}

#[derive(Clone, Debug, Default)]
pub struct SongDetails {
    pub duration_ms: u64,
    pub explicit: bool,
    pub album_uri: Option<String>,
    pub artist_uri: Option<String>,
}

impl Song {
    pub fn describe(&mut self, entity: &Entity) {
        if self.artists.is_empty() {
            self.artists = entity.artist_names();
        }
        if let Some(parent) = &entity.parent {
            self.album.clone_from(&parent.name);
        }
        if entity.image_url.is_some() {
            self.cover.clone_from(&entity.image_url);
        }
        self.details = Some(SongDetails {
            duration_ms: entity.duration_ms().unwrap_or_default(),
            explicit: entity.is_explicit(),
            album_uri: entity.parent.as_ref().map(|parent| parent.uri.clone()),
            artist_uri: entity.artist_uri().map(str::to_owned),
        });
    }
}

#[derive(Deserialize)]
pub(super) struct PlaylistPage {
    #[serde(flatten)]
    pub sheet: Option<PlaylistSheet>,
    #[serde(default, rename = "is_owned")]
    pub owned: bool,
    #[serde(default)]
    pub tracks: Vec<Song>,
    #[serde(default)]
    pub track_count: usize,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct PlaylistSheet {
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default, rename = "is_public")]
    pub public: bool,
}

pub struct Playlist {
    pub sheet: Option<PlaylistSheet>,
    pub songs: Vec<Song>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PlaylistChange {
    pub name: Option<String>,
    pub description: Option<String>,
    pub public: Option<bool>,
    pub picture: Option<PathBuf>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Match {
    pub uri: String,
    pub name: String,
    #[serde(default, alias = "authors")]
    pub artists: Vec<String>,
    #[serde(default)]
    pub author: String,
    #[serde(default, deserialize_with = "image")]
    pub image: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
pub struct SearchPage {
    #[serde(default)]
    pub tracks: Vec<Song>,
    #[serde(default)]
    pub artists: Vec<Match>,
    #[serde(default)]
    pub albums: Vec<Match>,
    #[serde(default)]
    pub playlists: Vec<Match>,
    #[serde(default)]
    pub shows: Vec<Match>,
    #[serde(default)]
    pub top_recommendations: Recommendations,
}

#[derive(Debug, Default, Deserialize)]
pub struct Recommendations {
    #[serde(default)]
    pub playlists: Vec<Match>,
}

#[derive(Deserialize)]
pub(super) struct QueuePage {
    #[serde(default)]
    pub next_tracks: Vec<QueuedSong>,
}

#[derive(Deserialize)]
pub(super) struct QueuedSong {
    pub uri: String,
    pub name: String,
    #[serde(default)]
    pub artist: String,
    #[serde(default)]
    pub provider: Provider,
}

#[derive(Clone, Copy, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub(super) enum Provider {
    Queue,
    #[default]
    #[serde(other)]
    Other,
}

impl From<QueuedSong> for Song {
    fn from(queued: QueuedSong) -> Self {
        Self {
            uri: queued.uri,
            name: queued.name,
            artists: vec![queued.artist],
            ..Self::default()
        }
    }
}

#[derive(Deserialize)]
pub(super) struct NowPlaying {
    pub currently_playing: Option<Current>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub struct Current {
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub uri: String,
    #[serde(default)]
    pub context_description: String,
    #[serde(default)]
    pub is_playing: bool,
}

impl Current {
    pub fn is_track(&self) -> bool {
        self.uri.starts_with("spotify:track:")
    }

    pub fn is_ad(&self) -> bool {
        self.uri.starts_with("spotify:ad:")
    }
}

#[derive(Deserialize)]
pub(super) struct LookupPage {
    #[serde(default)]
    pub entities: Vec<Entity>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Reference {
    pub name: String,
    #[serde(default)]
    pub uri: String,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Entity {
    pub uri: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    pub parent: Option<Reference>,
    #[serde(default)]
    pub contributors: Vec<Reference>,
    #[serde(default, deserialize_with = "image")]
    pub image_url: Option<String>,
    #[serde(default)]
    metadata: Vec<Metadata>,
}

#[derive(Clone, Debug, Deserialize)]
struct Metadata {
    field: String,
    value: String,
}

impl Entity {
    pub fn glimpse(uri: &str, name: &str, image_url: Option<String>) -> Self {
        Self {
            uri: uri.to_owned(),
            name: name.to_owned(),
            description: String::new(),
            parent: None,
            contributors: Vec::new(),
            image_url,
            metadata: Vec::new(),
        }
    }

    pub fn field(&self, name: &str) -> Option<&str> {
        self.metadata
            .iter()
            .find(|metadata| metadata.field == name)
            .map(|metadata| metadata.value.as_str())
    }

    pub fn number(&self, name: &str) -> Option<u64> {
        self.field(name).and_then(|value| value.parse().ok())
    }

    pub fn duration_ms(&self) -> Option<u64> {
        self.number("duration")
    }

    pub fn is_explicit(&self) -> bool {
        self.field("content_ratings")
            .is_some_and(|ratings| ratings.contains("EXPLICIT"))
    }

    pub fn is_verified(&self) -> bool {
        self.field("is_verified") == Some("true")
    }

    pub fn artist_names(&self) -> Vec<String> {
        self.contributors
            .iter()
            .map(|contributor| contributor.name.clone())
            .collect()
    }

    pub fn artist_uri(&self) -> Option<&str> {
        self.contributors
            .first()
            .map(|contributor| contributor.uri.as_str())
            .filter(|uri| ItemKind::of(uri) == ItemKind::Artist)
    }
}

#[derive(Deserialize)]
pub(super) struct ContainsPage {
    pub contains: HashMap<String, bool>,
}

#[derive(Deserialize)]
pub(super) struct DevicesPage {
    #[serde(default)]
    pub active_device_id: String,
    #[serde(default)]
    pub devices: Vec<Device>,
}

impl DevicesPage {
    pub fn stage(self) -> Stage {
        let active = self.active_device_id;
        let mut outlets: Vec<Outlet> = self
            .devices
            .into_iter()
            .map(|device| Outlet {
                active: !active.is_empty() && device.id == active,
                own: device.is_self,
                volume: device.volume / VOLUME_SCALE,
                kind: OutletKind::of(&device.kind),
                name: device.name,
                id: device.id,
            })
            .collect();
        if !active.is_empty() && !outlets.iter().any(|outlet| outlet.active) {
            outlets.push(Outlet {
                id: active,
                name: UNNAMED.to_owned(),
                active: true,
                ..Outlet::default()
            });
        }
        outlets.sort_by_key(|outlet| !outlet.own);
        let heard = outlets
            .iter()
            .find(|outlet| outlet.active && outlet.volume > 0.0)
            .or_else(|| outlets.iter().find(|outlet| outlet.own));
        Stage {
            volume: heard.map(|outlet| outlet.volume),
            outlets,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum OutletKind {
    Computer,
    Phone,
    Tablet,
    Screen,
    #[default]
    Speaker,
}

impl OutletKind {
    fn of(name: &str) -> Self {
        match name {
            "computer" => Self::Computer,
            "smartphone" | "phone" => Self::Phone,
            "tablet" => Self::Tablet,
            "tv" | "game_console" | "stb" => Self::Screen,
            _ => Self::Speaker,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Outlet {
    pub id: String,
    pub name: String,
    pub kind: OutletKind,
    pub volume: f32,
    pub active: bool,
    pub own: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Stage {
    pub volume: Option<f32>,
    pub outlets: Vec<Outlet>,
}

#[derive(Deserialize)]
pub(super) struct Device {
    #[serde(default, rename = "device_id")]
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default, rename = "device_type")]
    pub kind: String,
    #[serde(default)]
    pub is_self: bool,
    #[serde(default)]
    pub volume: f32,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn another_active_device_plays_elsewhere() {
        let elsewhere = |active: &str| {
            let page = format!(
                r#"{{"active_device_id":"{active}","devices":[{{"device_id":"phone","name":"Téléphone","device_type":"smartphone","volume":90}},{{"device_id":"pc","name":"Bureau","is_self":true,"volume":40}}]}}"#
            );
            let stage = serde_json::from_str::<DevicesPage>(&page).ok()?.stage();
            assert!(stage.outlets.first().is_some_and(|outlet| outlet.own));
            let playing = stage.outlets.into_iter().find(|outlet| outlet.active)?;
            (!playing.own).then_some(playing.name)
        };
        assert_eq!(elsewhere("phone").as_deref(), Some("Téléphone"));
        assert_eq!(elsewhere("hidden").as_deref(), Some(UNNAMED));
        assert_eq!(elsewhere("pc"), None);
        assert_eq!(elsewhere(""), None);
    }

    #[test]
    fn images_become_web_addresses() {
        assert_eq!(
            image_url("spotify:image:ab12").as_deref(),
            Some("https://i.scdn.co/image/ab12")
        );
        assert_eq!(
            image_url("spotify:mosaic:aa:bb").as_deref(),
            Some("https://mosaic.scdn.co/300/aabb")
        );
        assert_eq!(image_url("file:///secret"), None);
    }

    #[test]
    fn kinds_come_from_the_address() {
        let liked = liked_songs("spotify:user:me");
        assert_eq!(ItemKind::of(&liked), ItemKind::Playlist);
        assert_eq!(ItemKind::of("spotify:album:x"), ItemKind::Album);
        assert_eq!(ItemKind::of("spotify:ad:x"), ItemKind::Other);
    }
}
