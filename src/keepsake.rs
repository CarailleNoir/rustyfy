use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::catalog::{Page, Shelf};
use crate::safe;
use crate::spotify::{Entity, LibraryItem, User};

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Keepsake {
    pub user: User,
    pub avatar: Option<String>,
    pub library: Vec<LibraryItem>,
    pub entities: Vec<Entity>,
    pub shelves: Vec<Shelf>,
    pub pages: Vec<(String, Page)>,
}

impl Keepsake {
    pub fn load(file: &Path) -> Option<Self> {
        let text = fs::read(file).ok()?;
        serde_json::from_slice::<Self>(&text)
            .ok()
            .filter(|kept| !kept.user.username.is_empty())
    }

    pub fn save(&self, file: &Path) {
        if !self.user.username.is_empty()
            && let Ok(text) = serde_json::to_string(self)
        {
            let _ = safe::write(file, &text);
        }
    }

    pub fn learn(&mut self, entities: &[Entity]) {
        for entity in entities {
            match self
                .entities
                .iter_mut()
                .find(|known| known.uri == entity.uri)
            {
                Some(known) => known.clone_from(entity),
                None => self.entities.push(entity.clone()),
            }
        }
        let library = &self.library;
        self.entities
            .retain(|entity| library.iter().any(|item| item.uri == entity.uri));
    }

    pub fn put(&mut self, filled: &Shelf) {
        self.shelves.retain(|known| known.slot != filled.slot);
        self.shelves.push(filled.clone());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::spotify::{ItemKind, Song, SongDetails};

    #[test]
    fn a_page_comes_back_complete() -> Result<(), serde_json::Error> {
        let uri = "spotify:playlist:a";
        let song = Song {
            uri: "spotify:track:b".to_owned(),
            cover: Some("https://i.scdn.co/image/c".to_owned()),
            details: Some(SongDetails {
                duration_ms: 1000,
                ..SongDetails::default()
            }),
            saved: true,
            ..Song::default()
        };
        let page = Page {
            kind: ItemKind::Playlist,
            entity: Entity::glimpse(uri, "A", None),
            songs: vec![song],
            saved: true,
            albums: Vec::new(),
            playlists: Vec::new(),
        };
        let kept = Keepsake {
            pages: vec![(uri.to_owned(), page)],
            ..Keepsake::default()
        };
        let text = serde_json::to_string(&kept)?;
        let back: Keepsake = serde_json::from_str(&text)?;
        let song = &back.pages[0].1.songs[0];
        assert!(song.saved && song.cover.is_some());
        assert_eq!(
            song.details.as_ref().map(|details| details.duration_ms),
            Some(1000)
        );
        Ok(())
    }
}
