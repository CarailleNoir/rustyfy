use std::cmp::Reverse;
use std::collections::{BTreeSet, HashSet};
use std::hash::{BuildHasher, RandomState};
use std::mem::replace;
use std::ops::Range;
use std::rc::Rc;
use std::sync::Arc;

use slint::{Image, Model, ModelRc, SharedString, VecModel};

use crate::catalog::Details;
use crate::covers::{CoverKey, CoverSize};
use crate::player::Bans;
use crate::spotify::{ItemKind, Match, Song};
use crate::ui::{EntryRow, SongRow, SortKey};
use crate::view::artwork::Gallery;
use crate::words;

const WINDOW: usize = 40;
const KEPT_AROUND: usize = 80;

#[derive(Clone, Debug, PartialEq)]
pub struct Arrangement {
    pub words: String,
    pub key: SortKey,
    pub descending: bool,
}

impl Default for Arrangement {
    fn default() -> Self {
        Self {
            words: String::new(),
            key: SortKey::Original,
            descending: false,
        }
    }
}

impl Arrangement {
    fn keeps(&self, song: &Song) -> bool {
        self.words.is_empty()
            || words::contains(
                &format!("{} {} {}", song.name, song.artists.join(" "), song.album),
                &self.words,
            )
    }

    fn apply(&self, list: &[Song]) -> Vec<usize> {
        let mut shown: Vec<usize> = list
            .iter()
            .enumerate()
            .filter(|(_, song)| self.keeps(song))
            .map(|(index, _)| index)
            .collect();
        match self.key {
            SortKey::Original if self.descending => shown.reverse(),
            SortKey::Original => {}
            SortKey::Title => self.sort(&mut shown, |song| words::fold(&song.name), list),
            SortKey::Artist => self.sort(
                &mut shown,
                |song| {
                    let lead = song.artists.first().map(|name| words::fold(name));
                    (lead, words::fold(&song.album))
                },
                list,
            ),
            SortKey::Album => self.sort(&mut shown, |song| words::fold(&song.album), list),
            SortKey::Duration => self.sort(
                &mut shown,
                |song| song.details.as_ref().map(|details| details.duration_ms),
                list,
            ),
        }
        shown
    }

    fn sort<K: Ord>(&self, shown: &mut [usize], key: impl Fn(&Song) -> K, list: &[Song]) {
        if self.descending {
            shown.sort_by_cached_key(|&index| Reverse(key(&list[index])));
        } else {
            shown.sort_by_cached_key(|&index| key(&list[index]));
        }
    }
}

#[derive(Default)]
pub struct Songs {
    pub list: Vec<Song>,
    shown: Vec<usize>,
    arrangement: Arrangement,
    bans: Arc<Bans>,
    first: usize,
    hung: Range<usize>,
    picks: BTreeSet<usize>,
    anchor: Option<usize>,
    rows: Rc<VecModel<SongRow>>,
}

impl Songs {
    pub fn model(&self) -> ModelRc<SongRow> {
        ModelRc::from(Rc::clone(&self.rows))
    }

    pub fn replace(&mut self, list: Vec<Song>, gallery: &mut Gallery) {
        self.list = list;
        self.forget_picks();
        self.lay_out();
        self.first = 0;
        self.unveil(gallery);
    }

    fn lay_out(&mut self) {
        self.shown = self.arrangement.apply(&self.list);
        let rows: Vec<SongRow> = self.shown.iter().map(|&index| self.row(index)).collect();
        self.rows.set_vec(rows);
    }

    fn row(&self, index: usize) -> SongRow {
        let song = &self.list[index];
        SongRow {
            blocked: self.bans.covers(song),
            picked: self.picks.contains(&index),
            ..song_row(song)
        }
    }

    pub fn pick(&mut self, row: usize, extend: bool, add: bool) {
        let Some(chosen) = self.origin(row) else {
            return;
        };
        let start = self
            .anchor
            .filter(|_| extend)
            .and_then(|anchor| self.shown.iter().position(|&index| index == anchor));
        if !add {
            self.picks.clear();
        }
        if let Some(start) = start {
            let range = start.min(row)..=start.max(row);
            self.picks.extend(&self.shown[range]);
        } else {
            self.anchor = Some(chosen);
            if !add || !self.picks.remove(&chosen) {
                self.picks.insert(chosen);
            }
        }
        self.paint_picks();
    }

    pub fn pick_all(&mut self) {
        self.picks = self.shown.iter().copied().collect();
        self.paint_picks();
    }

    pub fn drop_picks(&mut self) {
        self.forget_picks();
        self.paint_picks();
    }

    pub fn picks(&self) -> Vec<(usize, &Song)> {
        self.shown
            .iter()
            .filter(|index| self.picks.contains(index))
            .map(|&index| (index, &self.list[index]))
            .collect()
    }

    fn forget_picks(&mut self) {
        self.picks.clear();
        self.anchor = None;
    }

    fn paint_picks(&self) {
        for (row, index) in self.shown.iter().enumerate() {
            let picked = self.picks.contains(index);
            if let Some(shown) = self.rows.row_data(row)
                && shown.picked != picked
            {
                self.rows.set_row_data(row, SongRow { picked, ..shown });
            }
        }
    }

    pub fn visible(&self) -> impl Iterator<Item = &Song> {
        self.shown.iter().map(|&index| &self.list[index])
    }

    pub fn origin(&self, row: usize) -> Option<usize> {
        self.shown.get(row).copied()
    }

    pub fn first_allowed(&self, songs: &[Song], anywhere: bool) -> usize {
        let allowed: Vec<usize> = songs
            .iter()
            .enumerate()
            .filter(|(_, song)| !self.bans.covers(song))
            .map(|(index, _)| index)
            .collect();
        let chosen = if anywhere && !allowed.is_empty() {
            let draw = RandomState::new().hash_one(songs.len());
            usize::try_from(draw % allowed.len() as u64).unwrap_or_default()
        } else {
            0
        };
        allowed.get(chosen).copied().unwrap_or_default()
    }

    pub fn start(&self, anywhere: bool) -> Option<usize> {
        let songs: Vec<Song> = self.visible().cloned().collect();
        (!songs.is_empty()).then(|| self.first_allowed(&songs, anywhere))
    }

    pub fn is_arranged(&self) -> bool {
        self.arrangement != Arrangement::default()
    }

    pub fn arrange(&mut self, arrangement: Arrangement, gallery: &mut Gallery) {
        if arrangement != self.arrangement {
            self.arrangement = arrangement;
            self.forget_picks();
            self.lay_out();
            self.first = 0;
            self.unveil(gallery);
        }
    }

    pub fn ban(&mut self, bans: &Arc<Bans>) {
        self.bans = Arc::clone(bans);
        self.refresh(|_| true);
    }

    pub fn update(&mut self, list: Vec<Song>, gallery: &mut Gallery) {
        let first = self.first.min(list.len().saturating_sub(1));
        let same = |index: usize| {
            let uri = |songs: &[Song]| songs.get(index).map(|song| song.uri.clone());
            uri(&self.list) == uri(&list)
        };
        let picks = self.picks.iter().copied().filter(|&index| same(index));
        let picks: BTreeSet<usize> = picks.collect();
        let anchor = self.anchor.filter(|&index| same(index));
        self.replace(list, gallery);
        self.picks = picks;
        self.anchor = anchor;
        self.paint_picks();
        self.reveal(first, gallery);
    }

    pub fn shift(&mut self, from: usize, to: usize, gallery: &mut Gallery) {
        if from.max(to) < self.list.len() && !self.is_arranged() {
            let song = self.list.remove(from);
            self.list.insert(to, song);
            self.forget_picks();
            self.lay_out();
            self.unveil(gallery);
        }
    }

    pub fn describe(&mut self, details: &Details, gallery: &mut Gallery) {
        details.apply(&mut self.list);
        if self.is_arranged() && self.arrangement.apply(&self.list) != self.shown {
            self.lay_out();
        }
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
        for (index, &place) in self.shown.iter().enumerate() {
            if concerned(&self.list[place])
                && let Some(shown) = self.rows.row_data(index)
            {
                let row = SongRow {
                    cover: shown.cover.clone(),
                    ..self.row(place)
                };
                if row != shown {
                    self.rows.set_row_data(index, row);
                }
            }
        }
    }

    fn unveil(&mut self, gallery: &mut Gallery) {
        let kept = self.first.saturating_sub(KEPT_AROUND)..self.first + WINDOW + KEPT_AROUND;
        let former = replace(&mut self.hung, kept.clone());
        for index in former.filter(|index| !kept.contains(index)) {
            if let Some(mut row) = self.rows.row_data(index)
                && row.cover.size().width > 0
            {
                row.cover = Image::default();
                self.rows.set_row_data(index, row);
            }
        }
        for index in self.first..(self.first + WINDOW).min(self.shown.len()) {
            let Some(mut row) = self.rows.row_data(index) else {
                continue;
            };
            if row.cover.size().width == 0 {
                let song = &self.list[self.shown[index]];
                row.cover = gallery.image(song.cover.as_deref(), CoverSize::Row);
                if row.cover.size().width > 0 {
                    self.rows.set_row_data(index, row);
                }
            }
        }
    }

    pub fn set_cover(&self, key: &CoverKey, image: &Image) {
        if key.size != CoverSize::Row {
            return;
        }
        let shown = self.visible().enumerate().skip(self.first).take(WINDOW);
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
        ItemKind::Album if !found.kind.is_empty() => found
            .year()
            .into_iter()
            .chain([found.kind.as_str()])
            .collect::<Vec<_>>()
            .join(" • "),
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
        blocked: false,
        picked: false,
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
    fn songs_are_filtered_and_sorted_without_losing_their_place() {
        let song = |name: &str, artist: &str| Song {
            name: name.to_owned(),
            artists: vec![artist.to_owned()],
            ..Song::default()
        };
        let list = [
            song("Été", "Nova"),
            song("Aube", "Kaito"),
            song("Encore", "Nova"),
        ];
        let by = |words: &str, key, descending| {
            let words = words.to_owned();
            Arrangement {
                words,
                key,
                descending,
            }
            .apply(&list)
        };
        assert_eq!(by("", SortKey::Original, false), [0, 1, 2]);
        assert_eq!(by("", SortKey::Title, false), [1, 2, 0]);
        assert_eq!(by("", SortKey::Title, true), [0, 2, 1]);
        assert_eq!(by("nova", SortKey::Original, false), [0, 2]);
        assert_eq!(by("ete", SortKey::Artist, false), [0]);
    }

    #[test]
    fn songs_are_picked_one_by_one_or_by_range() {
        let list: Vec<Song> = (0..6)
            .map(|index| Song {
                uri: format!("spotify:track:{index}"),
                ..Song::default()
            })
            .collect();
        let mut songs = Songs {
            shown: vec![5, 4, 3, 2, 1, 0],
            list,
            ..Songs::default()
        };
        let places = |songs: &Songs| -> Vec<usize> {
            songs.picks().into_iter().map(|(place, _)| place).collect()
        };
        songs.pick(1, false, false);
        assert_eq!(places(&songs), [4]);
        songs.pick(3, true, false);
        assert_eq!(places(&songs), [4, 3, 2]);
        songs.pick(2, false, true);
        songs.pick(5, false, true);
        assert_eq!(places(&songs), [4, 2, 0]);
        songs.pick(0, false, false);
        assert_eq!(places(&songs), [5]);
        songs.pick_all();
        assert_eq!(places(&songs).len(), 6);
        songs.drop_picks();
        assert!(places(&songs).is_empty());
    }

    #[test]
    fn large_numbers_are_grouped() {
        assert_eq!(thousands(999), "999");
        assert_eq!(thousands(1_234_567), "1\u{202f}234\u{202f}567");
    }
}
