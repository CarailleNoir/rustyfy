use std::collections::{HashMap, HashSet};
use std::hash::{BuildHasher, Hash, RandomState};
use std::sync::Arc;

use super::Bans;
use crate::spotify::Song;

const ARTIST_SEPARATOR: &str = " — ";
const WOBBLE: f64 = 0.3;

#[derive(Debug)]
pub struct Sequence {
    songs: Arc<[Song]>,
    order: Vec<usize>,
    position: usize,
    looping: bool,
    silent: HashSet<String>,
    bans: Arc<Bans>,
    withdrawn: HashSet<usize>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Stay,
    Advance,
    Restore,
}

impl Sequence {
    pub fn new(songs: Arc<[Song]>, index: usize, shuffled: bool, looping: bool) -> Option<Self> {
        if index >= songs.len() {
            return None;
        }
        let mut sequence = Self {
            order: (0..songs.len()).collect(),
            songs,
            position: index,
            looping,
            silent: HashSet::new(),
            bans: Arc::default(),
            withdrawn: HashSet::new(),
        };
        if shuffled {
            sequence.shuffle(true);
        }
        Some(sequence)
    }

    pub fn shuffle(&mut self, enabled: bool) {
        let current = self.order[self.position];
        self.order = (0..self.songs.len()).collect();
        if enabled {
            self.order = spread(&self.songs, &RandomState::new());
            self.order.retain(|index| *index != current);
            self.order.insert(0, current);
            self.position = 0;
        } else {
            self.position = current;
        }
    }

    pub fn jump_to(&mut self, uri: &str) -> bool {
        let wanted = (self.position + 1..self.order.len())
            .chain(0..=self.position)
            .find(|&position| self.songs[self.order[position]].uri == uri);
        self.position = wanted.unwrap_or(self.position);
        wanted.is_some()
    }

    pub fn forgive(&mut self, uris: &[String]) {
        self.silent.retain(|uri| !uris.contains(uri));
    }

    pub fn skip_silent(&mut self, uris: impl IntoIterator<Item = String>) {
        self.silent.extend(uris);
    }

    pub fn ban(&mut self, bans: Arc<Bans>) {
        self.bans = bans;
    }

    pub fn withdraw(&mut self, rank: usize) -> bool {
        let found = (self.position + 1..self.order.len())
            .filter(|&position| self.is_audible(position))
            .nth(rank);
        if let Some(position) = found {
            self.withdrawn.insert(self.order[position]);
        }
        found.is_some()
    }

    pub fn rearrange(&mut self, from: usize, to: usize) -> bool {
        let shown: Vec<usize> = (self.position + 1..self.order.len())
            .filter(|&position| self.is_audible(position))
            .collect();
        let (Some(&from), Some(&to)) = (shown.get(from), shown.get(to)) else {
            return false;
        };
        let index = self.order.remove(from);
        self.order.insert(to, index);
        true
    }

    pub fn take(&mut self, rank: usize) -> Option<Song> {
        let song = self.remaining().nth(rank).cloned();
        self.withdraw(rank);
        song
    }

    pub fn is_next(&self, rank: usize, uri: &str) -> bool {
        self.remaining()
            .nth(rank)
            .is_some_and(|song| song.uri == uri)
    }

    fn is_audible(&self, position: usize) -> bool {
        let index = self.order[position];
        let song = &self.songs[index];
        !self.withdrawn.contains(&index)
            && !self.silent.contains(&song.uri)
            && !self.bans.covers(song)
    }

    pub fn set_looping(&mut self, looping: bool) {
        self.looping = looping;
    }

    pub fn current(&self) -> &Song {
        &self.songs[self.order[self.position]]
    }

    pub fn upcoming(&self) -> Option<&Song> {
        self.following()
            .map(|position| &self.songs[self.order[position]])
    }

    pub fn remaining(&self) -> impl Iterator<Item = &Song> {
        (self.position + 1..self.order.len())
            .filter(|&position| self.is_audible(position))
            .map(|position| &self.songs[self.order[position]])
    }

    pub fn is_current(&self, uri: &str, description: &str) -> bool {
        is_heard(self.current(), uri, description)
    }

    pub fn follow(&self, uri: &str, description: &str, after_advertisement: bool) -> Step {
        let heard = |song: &Song| is_heard(song, uri, description);
        let upcoming = self.upcoming();
        if self.current().uri == uri {
            Step::Stay
        } else if upcoming.is_some_and(|song| song.uri == uri) {
            Step::Advance
        } else if heard(self.current()) {
            Step::Stay
        } else if upcoming.is_some_and(heard) {
            Step::Advance
        } else if after_advertisement {
            Step::Restore
        } else {
            Step::Stay
        }
    }

    pub fn advance(&mut self) -> bool {
        let following = self.following();
        self.position = following.unwrap_or(self.position);
        following.is_some()
    }

    pub fn step_back(&mut self) -> bool {
        let earlier = (0..self.position)
            .rev()
            .find(|&position| self.is_audible(position));
        self.position = earlier.unwrap_or(self.position);
        earlier.is_some()
    }

    fn following(&self) -> Option<usize> {
        let restarted = if self.looping { self.position + 1 } else { 0 };
        (self.position + 1..self.order.len())
            .chain(0..restarted)
            .find(|&position| self.is_audible(position))
    }
}

fn spread(songs: &[Song], random: &RandomState) -> Vec<usize> {
    let mut groups: HashMap<&str, Vec<usize>> = HashMap::new();
    for (index, song) in songs.iter().enumerate() {
        let artist = song.artists.first().map_or("", String::as_str);
        groups.entry(artist).or_default().push(index);
    }
    let mut placed = Vec::with_capacity(songs.len());
    for (artist, mut group) in groups {
        group.sort_by_cached_key(|index| random.hash_one(index));
        let step = 1.0 / whole(group.len());
        let start = chance(random, artist) * step;
        for (rank, index) in group.into_iter().enumerate() {
            let wobble = (chance(random, &(index, artist)) - 0.5) * step * WOBBLE;
            placed.push((start + whole(rank) * step + wobble, index));
        }
    }
    placed.sort_by(|one, two| one.0.total_cmp(&two.0));
    placed.into_iter().map(|(_, index)| index).collect()
}

fn whole(number: usize) -> f64 {
    f64::from(u32::try_from(number).unwrap_or(u32::MAX))
}

fn chance(random: &RandomState, seed: &(impl Hash + ?Sized)) -> f64 {
    let bits = u32::try_from(random.hash_one(seed) >> 32).unwrap_or_default();
    f64::from(bits) / f64::from(u32::MAX)
}

pub fn is_heard(song: &Song, uri: &str, description: &str) -> bool {
    song.uri == uri
        || description
            .strip_prefix(song.name.as_str())
            .and_then(|rest| rest.strip_prefix(ARTIST_SEPARATOR))
            .is_some_and(|artists| {
                song.artists
                    .first()
                    .is_none_or(|artist| artists.starts_with(artist.as_str()))
            })
}

#[cfg(test)]
mod tests {
    use super::super::Ban;
    use super::*;

    fn sequence(count: usize, index: usize, shuffled: bool, looping: bool) -> Sequence {
        let songs = (0..count)
            .map(|number| Song {
                uri: number.to_string(),
                name: format!("titre {number}"),
                ..Song::default()
            })
            .collect();
        match Sequence::new(songs, index, shuffled, looping) {
            Some(sequence) => sequence,
            None => panic!("une liste valide doit donner une suite"),
        }
    }

    #[test]
    fn songs_can_be_rearranged() {
        let mut sequence = sequence(6, 1, false, false);
        assert!(sequence.withdraw(1));
        assert!(sequence.is_next(1, "4"));
        assert!(sequence.rearrange(2, 0));
        let after: Vec<&str> = sequence.remaining().map(|song| song.uri.as_str()).collect();
        assert_eq!(after, ["5", "2", "4"]);
        assert!(sequence.rearrange(0, 1));
        let after: Vec<&str> = sequence.remaining().map(|song| song.uri.as_str()).collect();
        assert_eq!(after, ["2", "5", "4"]);
        assert!(!sequence.rearrange(3, 0));
        assert_eq!(sequence.current().uri, "1");
    }

    #[test]
    fn stops_at_both_ends() {
        let mut sequence = sequence(2, 0, false, false);
        assert!(!sequence.step_back());
        assert!(sequence.advance());
        assert!(!sequence.advance());
        assert_eq!(sequence.current().uri, "1");
        assert!(sequence.upcoming().is_none());
    }

    #[test]
    fn starts_again_when_looping() {
        let mut sequence = sequence(2, 1, false, true);
        assert!(sequence.advance());
        assert_eq!(sequence.current().uri, "0");
    }

    #[test]
    fn shuffling_keeps_every_song_and_the_current_one() {
        let mut sequence = sequence(40, 7, true, false);
        assert_eq!(sequence.current().uri, "7");
        let mut heard: Vec<String> = sequence.remaining().map(|song| song.uri.clone()).collect();
        heard.push(sequence.current().uri.clone());
        heard.sort();
        heard.dedup();
        assert_eq!(heard.len(), 40);
        sequence.shuffle(false);
        assert_eq!(sequence.current().uri, "7");
        assert_eq!(sequence.upcoming().map(|song| song.uri.as_str()), Some("8"));
    }

    #[test]
    fn shuffling_keeps_an_artist_from_following_itself() {
        let songs: Vec<Song> = (0..60)
            .map(|number| Song {
                uri: number.to_string(),
                artists: vec![["A", "B", "C"][number % 3].to_owned()],
                ..Song::default()
            })
            .collect();
        let order = spread(&songs, &RandomState::new());
        let close = order
            .windows(3)
            .filter(|near| near.iter().all(|&index| index % 3 == near[0] % 3))
            .count();
        assert!(close <= 2, "{close}");
    }

    #[test]
    fn banned_songs_leave_the_list() {
        let mut sequence = sequence(4, 0, false, false);
        let bans = Bans::new(&[Ban {
            uri: "1".to_owned(),
            name: String::new(),
        }]);
        sequence.ban(Arc::new(bans));
        assert_eq!(sequence.upcoming().map(|song| song.uri.as_str()), Some("2"));
        assert!(sequence.withdraw(0));
        assert_eq!(sequence.upcoming().map(|song| song.uri.as_str()), Some("3"));
        assert!(!sequence.withdraw(5));
    }

    #[test]
    fn follows_the_list_and_recovers_after_an_advertisement() {
        let sequence = sequence(3, 0, false, false);
        assert_eq!(sequence.follow("0", "titre 0", true), Step::Stay);
        assert_eq!(sequence.follow("1", "titre 1", false), Step::Advance);
        assert_eq!(sequence.follow("autre", "titre 1 — X", true), Step::Advance);
        assert_eq!(sequence.follow("autre", "autre", false), Step::Stay);
        assert_eq!(sequence.follow("autre", "autre", true), Step::Restore);
    }

    #[test]
    fn namesakes_are_told_apart() {
        let named = |uri: &str, artist: &str| Song {
            uri: uri.to_owned(),
            name: "Hurt".to_owned(),
            artists: vec![artist.to_owned()],
            ..Song::default()
        };
        let songs = Arc::from([named("a", "NIN"), named("b", "Cash")]);
        let Some(mut sequence) = Sequence::new(songs, 0, false, false) else {
            panic!("une liste valide doit donner une suite");
        };
        assert_eq!(sequence.follow("b", "Hurt — Cash", false), Step::Advance);
        assert_eq!(sequence.follow("x", "Hurt — Cash", false), Step::Advance);
        assert_eq!(sequence.follow("x", "Hurt — NIN", false), Step::Stay);
        assert!(sequence.jump_to("b"));
        assert!(!sequence.jump_to("c"));
        assert_eq!(sequence.current().uri, "b");
    }

    #[test]
    fn silent_songs_are_skipped_both_ways() {
        let mut sequence = sequence(3, 0, false, false);
        sequence.skip_silent(["1".to_owned()]);
        assert_eq!(sequence.remaining().count(), 1);
        assert!(sequence.advance());
        assert_eq!(sequence.current().uri, "2");
        assert!(sequence.step_back());
        assert_eq!(sequence.current().uri, "0");
        sequence.skip_silent(["0".to_owned(), "2".to_owned()]);
        sequence.set_looping(true);
        assert!(!sequence.advance());
    }

    #[test]
    fn rejects_an_index_outside_the_list() {
        assert!(Sequence::new(Arc::from([Song::default()]), 1, false, false).is_none());
    }
}
