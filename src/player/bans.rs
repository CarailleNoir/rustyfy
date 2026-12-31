use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use super::Playback;
use crate::spotify::{ItemKind, Song};
use crate::words::fold;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ban {
    pub uri: String,
    pub name: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Bans {
    uris: HashSet<String>,
    artists: HashSet<String>,
}

impl Bans {
    pub fn new(list: &[Ban]) -> Self {
        Self {
            uris: list.iter().map(|ban| ban.uri.clone()).collect(),
            artists: list
                .iter()
                .filter(|ban| ItemKind::of(&ban.uri) == ItemKind::Artist)
                .map(|ban| fold(&ban.name))
                .collect(),
        }
    }

    pub fn covers(&self, song: &Song) -> bool {
        self.concerns(&song.uri, &song.artists)
    }

    pub fn covers_playing(&self, playback: &Playback) -> bool {
        self.concerns(&playback.uri, &playback.artists)
    }

    fn concerns(&self, uri: &str, artists: &[String]) -> bool {
        self.uris.contains(uri)
            || (!self.artists.is_empty()
                && artists
                    .iter()
                    .any(|name| self.artists.contains(&fold(name))))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ban(uri: &str, name: &str) -> Ban {
        Ban {
            uri: uri.to_owned(),
            name: name.to_owned(),
        }
    }

    #[test]
    fn a_banned_artist_is_recognised_even_as_a_guest() {
        let bans = Bans::new(&[
            ban("spotify:artist:a", "Zoé"),
            ban("spotify:track:t", "Refrain"),
        ]);
        let song = |uri: &str, artists: &[&str]| Song {
            uri: uri.to_owned(),
            artists: artists.iter().map(|&name| name.to_owned()).collect(),
            ..Song::default()
        };
        assert!(bans.covers(&song("spotify:track:x", &["Autre", "ZOE"])));
        assert!(bans.covers(&song("spotify:track:t", &["Autre"])));
        assert!(!bans.covers(&song("spotify:track:x", &["Refrain"])));
        let playing = Playback {
            artists: vec!["Tyler, The Creator".to_owned()],
            ..Playback::default()
        };
        let bans = Bans::new(&[ban("spotify:artist:b", "Tyler, The Creator")]);
        assert!(bans.covers_playing(&playing));
    }
}
