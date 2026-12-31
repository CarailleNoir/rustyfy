use std::collections::HashSet;
use std::rc::Rc;

use slint::{Image, Model, ModelRc, SharedString, VecModel};

use crate::catalog::Details;
use crate::covers::{CoverKey, CoverSize};
use crate::spotify::{ItemKind, Match, Song};
use crate::ui::{EntryRow, SongRow};
use crate::view::artwork::Gallery;

const WINDOW: usize = 40;
const KEPT_AROUND: usize = 80;

#[derive(Default)]
pub struct Songs {
    pub list: Vec<Song>,
    first: usize,
    rows: Rc<VecModel<SongRow>>,
}

impl Songs {
    pub fn model(&self) -> ModelRc<SongRow> {
        ModelRc::from(Rc::clone(&self.rows))
    }

    pub fn replace(&mut self, list: Vec<Song>, gallery: &mut Gallery) {
        self.rows
            .set_vec(list.iter().map(song_row).collect::<Vec<_>>());
        self.list = list;
        self.first = 0;
        self.unveil(gallery);
    }

    pub fn update(&mut self, list: Vec<Song>, gallery: &mut Gallery) {
        let first = self.first.min(list.len().saturating_sub(1));
        self.replace(list, gallery);
        self.reveal(first, gallery);
    }

    pub fn describe(&mut self, details: &Details, gallery: &mut Gallery) {
        details.apply(&mut self.list);
        let described: HashSet<&str> = details
            .entities
            .iter()
            .map(|entity| entity.uri.as_str())
            .collect();
        self.refresh(|song| described.contains(song.uri.as_str()));
        self.unveil(gallery);
    }

    pub fn reveal(&mut self, first: usize, gallery: &mut Gallery) {
        self.first = first;
        self.unveil(gallery);
    }

    fn refresh(&self, concerned: impl Fn(&Song) -> bool) {
        for (index, song) in self.list.iter().enumerate() {
            if concerned(song)
                && let Some(shown) = self.rows.row_data(index)
            {
                let row = SongRow {
                    cover: shown.cover.clone(),
                    ..song_row(song)
                };
                if row != shown {
                    self.rows.set_row_data(index, row);
                }
            }
        }
    }

    fn unveil(&self, gallery: &mut Gallery) {
        let kept = self.first.saturating_sub(KEPT_AROUND)..self.first + WINDOW + KEPT_AROUND;
        let shown = self.first..self.first + WINDOW;
        for (index, song) in self.list.iter().enumerate() {
            let Some(mut row) = self.rows.row_data(index) else {
                continue;
            };
            let hung = row.cover.size().width > 0;
            if hung && !kept.contains(&index) {
                row.cover = Image::default();
            } else if !hung && shown.contains(&index) {
                row.cover = gallery.image(song.cover.as_deref(), CoverSize::Row);
                if row.cover.size().width == 0 {
                    continue;
                }
            } else {
                continue;
            }
            self.rows.set_row_data(index, row);
        }
    }

    pub fn set_cover(&self, key: &CoverKey, image: &Image) {
        if key.size != CoverSize::Row {
            return;
        }
        let shown = self.list.iter().enumerate().skip(self.first).take(WINDOW);
        for (index, song) in shown {
            if song.cover.as_ref() == Some(&key.url)
                && let Some(mut row) = self.rows.row_data(index)
            {
                row.cover = image.clone();
                self.rows.set_row_data(index, row);
            }
        }
    }

    pub fn set_saved(&mut self, uri: &str, saved: bool) {
        for song in &mut self.list {
            if song.uri == uri {
                song.saved = saved;
            }
        }
        self.refresh(|song| song.uri == uri);
    }

    pub fn find(&self, uri: &str) -> Option<&Song> {
        self.list.iter().find(|song| song.uri == uri)
    }
}

pub struct Entries {
    names: Vec<SharedString>,
    urls: Vec<Option<String>>,
    rows: Rc<VecModel<EntryRow>>,
    size: CoverSize,
}

impl Entries {
    pub fn new(size: CoverSize) -> Self {
        Self {
            names: Vec::new(),
            urls: Vec::new(),
            rows: Rc::default(),
            size,
        }
    }

    pub fn of_matches(matches: &[Match], size: CoverSize, gallery: &mut Gallery) -> Self {
        let mut entries = Self::new(size);
        let rows = matches
            .iter()
            .map(|found| (entry_row(found), found.image.clone()));
        entries.replace(rows, gallery);
        entries
    }

    pub fn model(&self) -> ModelRc<EntryRow> {
        ModelRc::from(Rc::clone(&self.rows))
    }

    pub fn replace(
        &mut self,
        entries: impl IntoIterator<Item = (EntryRow, Option<String>)>,
        gallery: &mut Gallery,
    ) {
        let (rows, urls): (Vec<_>, Vec<_>) = entries
            .into_iter()
            .map(|(mut row, url)| {
                if !row.liked {
                    row.cover = gallery.image(url.as_deref(), self.size);
                }
                (row, url)
            })
            .unzip();
        self.urls = urls;
        self.names = rows.iter().map(|row| row.title.clone()).collect();
        self.rows.set_vec(rows);
    }

    pub fn hide_titles(&self) {
        for index in 0..self.rows.row_count() {
            if let Some(row) = self
                .rows
                .row_data(index)
                .filter(|row| !row.subtitle.is_empty())
            {
                self.rows.set_row_data(
                    index,
                    EntryRow {
                        untitled: true,
                        ..row
                    },
                );
            }
        }
    }

    pub fn find(&self, uri: &str) -> Option<(SharedString, Option<String>)> {
        let index = self.rows.iter().position(|row| row.uri == uri)?;
        Some((
            self.names.get(index)?.clone(),
            self.urls.get(index)?.clone(),
        ))
    }

    pub fn first(&self) -> EntryRow {
        self.rows.row_data(0).unwrap_or_default()
    }

    pub fn set_cover(&self, key: &CoverKey, image: &Image) {
        if key.size != self.size {
            return;
        }
        for (index, url) in self.urls.iter().enumerate() {
            if url.as_ref() == Some(&key.url)
                && let Some(mut row) = self.rows.row_data(index)
            {
                row.cover = image.clone();
                self.rows.set_row_data(index, row);
            }
        }
    }
}

pub fn entry_row(found: &Match) -> EntryRow {
    let kind = ItemKind::of(&found.uri);
    let subtitle = match kind {
        ItemKind::Artist => "Artiste".to_owned(),
        ItemKind::Playlist if found.author == "Spotify" => "Par Spotify".to_owned(),
        ItemKind::Playlist | ItemKind::Show => found.author.clone(),
        _ => found.artists.join(", "),
    };
    EntryRow {
        uri: found.uri.as_str().into(),
        title: found.name.as_str().into(),
        subtitle: subtitle.into(),
        round: kind == ItemKind::Artist,
        ..EntryRow::default()
    }
}

fn song_row(song: &Song) -> SongRow {
    let details = song.details.as_ref();
    SongRow {
        uri: song.uri.as_str().into(),
        title: song.name.as_str().into(),
        artists: song.artists.join(", ").into(),
        album: song.album.as_str().into(),
        duration: details.map_or_else(SharedString::default, |details| {
            clock(details.duration_ms).into()
        }),
        explicit: details.is_some_and(|details| details.explicit),
        saved: song.saved,
        cover: Image::default(),
    }
}

pub fn clock(milliseconds: u64) -> String {
    let seconds = milliseconds / 1000;
    let (hours, minutes, seconds) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    if hours > 0 {
        format!("{hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes}:{seconds:02}")
    }
}

pub fn long_duration(milliseconds: u64) -> String {
    let seconds = milliseconds / 1000;
    let (hours, minutes) = (seconds / 3600, seconds / 60 % 60);
    if hours > 0 {
        format!("{hours} h {minutes} min")
    } else {
        format!("{minutes} min {} s", seconds % 60)
    }
}

pub fn thousands(number: u64) -> String {
    let digits = number.to_string();
    let mut grouped = String::with_capacity(digits.len() + digits.len() / 3);
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            grouped.push('\u{202f}');
        }
        grouped.push(digit);
    }
    grouped
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn durations_are_written_like_spotify() {
        assert_eq!(clock(176_190), "2:56");
        assert_eq!(clock(3_725_000), "1:02:05");
        assert_eq!(long_duration(132_000), "2 min 12 s");
        assert_eq!(long_duration(46_080_000), "12 h 48 min");
    }

    #[test]
    fn large_numbers_are_grouped() {
        assert_eq!(thousands(999), "999");
        assert_eq!(thousands(1_234_567), "1\u{202f}234\u{202f}567");
    }
}
