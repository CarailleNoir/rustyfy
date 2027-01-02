use slint::Global;

use super::View;
use crate::catalog::Query;
use crate::player::Command;
use crate::spotify::Song;
use crate::ui::{Page as PageView, SongSource};

const MOST_QUEUED: usize = 100;

impl View {
    pub(super) fn pick_song(&mut self, source: SongSource, row: usize, extend: bool, add: bool) {
        if source == SongSource::Page {
            self.page_songs.pick(row, extend, add);
            self.count_picks();
        }
    }

    pub(super) fn pick_all(&mut self) {
        self.page_songs.pick_all();
        self.count_picks();
    }

    pub(super) fn drop_picks(&mut self) {
        self.page_songs.drop_picks();
        self.count_picks();
    }

    pub(super) fn count_picks(&self) {
        let page = PageView::get(&self.window);
        let picks = self.page_songs.picks();
        page.set_picked(i32::try_from(picks.len()).unwrap_or(i32::MAX));
        page.set_picks_saved(!picks.is_empty() && picks.iter().all(|(_, song)| song.saved));
    }

    fn picked_uris(&self, wanted: impl Fn(&Song) -> bool) -> Vec<String> {
        self.page_songs
            .picks()
            .into_iter()
            .filter(|(_, song)| wanted(song))
            .map(|(_, song)| song.uri.clone())
            .collect()
    }

    pub(super) fn gather_picks(&mut self, playlist: &str) {
        let content = self.picked_uris(|_| true);
        if content.is_empty() {
            return;
        }
        if playlist.is_empty() {
            self.create_playlist(content);
        } else {
            self.ask(Query::AddToPlaylist {
                playlist: playlist.to_owned(),
                content,
            });
        }
        self.drop_picks();
    }

    pub(super) fn queue_picks(&mut self) {
        let songs: Vec<Song> = self
            .page_songs
            .picks()
            .into_iter()
            .take(MOST_QUEUED)
            .map(|(_, song)| song.clone())
            .collect();
        self.notify(&format!(
            "{} titres ajoutés à la file d’attente",
            songs.len()
        ));
        for song in songs {
            self.order(Command::Enqueue(Box::new(song)));
        }
        self.drop_picks();
    }

    pub(super) fn save_picks(&mut self, saved: bool) {
        let songs = self.picked_uris(|song| song.saved != saved);
        if !songs.is_empty() {
            self.ask(Query::SaveSongs { songs, saved });
        }
        self.drop_picks();
    }

    pub(super) fn remove_picks(&mut self) {
        let Some(playlist) = self.page.as_ref().map(|open| open.page.entity.uri.clone()) else {
            return;
        };
        let songs: Vec<(usize, String)> = self
            .page_songs
            .picks()
            .into_iter()
            .map(|(position, song)| (position, song.uri.clone()))
            .collect();
        if !songs.is_empty() && self.owns(&playlist) {
            self.ask(Query::RemoveFromPlaylist { playlist, songs });
            self.drop_picks();
        }
    }
}
