use std::sync::Arc;

use slint::{Global, ModelRc, VecModel};

use super::{Undo, View};
use crate::player::{Ban, Bans, Command};
use crate::spotify::{ItemKind, Song};
use crate::ui::{Bin, Blocked};

impl View {
    pub(super) fn block_song(&mut self, uri: &str) {
        let Some(song) = self.song(uri) else {
            return;
        };
        self.block(Ban {
            name: format!("{}, {}", song.name, song.artists.join(", ")),
            uri: song.uri,
        });
    }

    pub(super) fn block_artist(&mut self, song: &str) {
        let Some(song) = self.song(song) else {
            return;
        };
        let artist = song.details.and_then(|details| details.artist_uri);
        if let (Some(uri), Some(name)) = (artist, song.artists.into_iter().next()) {
            self.block(Ban { uri, name });
        }
    }

    fn block(&mut self, ban: Ban) {
        let message = format!("« {} » ne sera plus joué", ban.name);
        self.settings.blocked.retain(|known| known.uri != ban.uri);
        let undo = Undo::Ban(ban.uri.clone());
        self.settings.blocked.push(ban);
        self.settings.save();
        self.apply_bans();
        self.offer_undo(&message, undo);
    }

    pub(super) fn unblock(&mut self, uri: &str) {
        let bans = &self.settings.blocked;
        let concerned = self.song(uri).map(|song| {
            let artist = song.details.and_then(|details| details.artist_uri);
            (song.artists, artist)
        });
        let kept = bans.iter().filter(|ban| {
            let artist = ItemKind::of(&ban.uri) == ItemKind::Artist;
            let named = concerned.as_ref().is_some_and(|(names, uri)| {
                artist && (names.contains(&ban.name) || uri.as_ref() == Some(&ban.uri))
            });
            ban.uri != uri && !named
        });
        self.settings.blocked = kept.cloned().collect();
        self.settings.save();
        self.apply_bans();
    }

    pub(super) fn lift_ban(&mut self, uri: &str) {
        self.settings.blocked.retain(|ban| ban.uri != uri);
        self.settings.save();
        self.apply_bans();
    }

    pub(super) fn apply_bans(&mut self) {
        let bans = Arc::new(Bans::new(&self.settings.blocked));
        for songs in [
            &mut self.page_songs,
            &mut self.result_songs,
            &mut self.queue,
            &mut self.listened,
        ] {
            songs.ban(&bans);
        }
        self.order(Command::Ban(bans));
        let entries: VecModel<Blocked> = self
            .settings
            .blocked
            .iter()
            .rev()
            .map(|ban| Blocked {
                uri: ban.uri.as_str().into(),
                name: ban.name.as_str().into(),
                artist: ItemKind::of(&ban.uri) == ItemKind::Artist,
            })
            .collect();
        Bin::get(&self.window).set_entries(ModelRc::new(entries));
    }

    pub(super) fn song(&self, uri: &str) -> Option<Song> {
        [
            &self.page_songs,
            &self.result_songs,
            &self.queue,
            &self.listened,
        ]
        .iter()
        .find_map(|songs| songs.find(uri))
        .cloned()
    }
}
