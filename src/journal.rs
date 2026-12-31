use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::player::{Playback, Program};
use crate::spotify::{Song, SongDetails};

const MOST: usize = 5000;
const SPARE: usize = 500;
const LEAST_HEARD: Duration = Duration::from_secs(30);
const HOUR: u64 = 3600;
const DAY: u64 = 24 * HOUR;
const HOURS: usize = 24;
const RANKED: usize = 5;
const SEPARATOR: &str = ", ";

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Listen {
    pub at: u64,
    pub seconds: u64,
    pub uri: String,
    pub title: String,
    pub artists: String,
    pub artist_uri: Option<String>,
    pub album: String,
    pub cover: Option<String>,
    pub length_ms: u64,
}

impl Listen {
    fn of(playback: &Playback) -> Self {
        Self {
            at: now(),
            seconds: 0,
            uri: playback.uri.clone(),
            title: playback.title.clone(),
            artists: playback.artists.clone(),
            artist_uri: playback.artist_uri.clone(),
            album: playback.album.clone(),
            cover: playback.cover.clone(),
            length_ms: playback.duration_ms,
        }
    }

    pub fn song(&self) -> Song {
        Song {
            uri: self.uri.clone(),
            name: self.title.clone(),
            artists: self.artists.split(SEPARATOR).map(str::to_owned).collect(),
            album: self.album.clone(),
            cover: self.cover.clone(),
            details: Some(SongDetails {
                duration_ms: self.length_ms,
                artist_uri: self.artist_uri.clone(),
                ..SongDetails::default()
            }),
            saved: false,
        }
    }

    fn lead(&self) -> &str {
        self.artists.split(SEPARATOR).next().unwrap_or_default()
    }
}

#[derive(Default)]
pub struct Stopwatch {
    current: Option<Listen>,
    heard: Duration,
    running: Option<Instant>,
}

impl Stopwatch {
    pub fn follow(&mut self, playback: &Playback, moment: Instant) -> Option<Listen> {
        if let Some(since) = self.running.take() {
            self.heard += moment.saturating_duration_since(since);
        }
        let music = playback.program == Program::Music && !playback.uri.is_empty();
        let same = self
            .current
            .as_ref()
            .is_some_and(|listen| music && listen.uri == playback.uri);
        let finished = if same {
            if let Some(listen) = &mut self.current {
                let at = listen.at;
                *listen = Listen::of(playback);
                listen.at = at;
            }
            None
        } else {
            let finished = self.stop();
            self.current = music.then(|| Listen::of(playback));
            finished
        };
        self.running = (music && playback.playing).then_some(moment);
        finished
    }

    pub fn stop(&mut self) -> Option<Listen> {
        if let Some(since) = self.running.take() {
            self.heard += since.elapsed();
        }
        let heard = std::mem::take(&mut self.heard);
        let mut listen = self.current.take()?;
        listen.seconds = heard.as_secs();
        (heard >= LEAST_HEARD).then_some(listen)
    }
}

pub struct Rank {
    pub listen: Listen,
    pub count: usize,
    pub seconds: u64,
}

#[derive(Default)]
pub struct Summary {
    pub seconds: u64,
    pub songs: usize,
    pub artists: usize,
    pub days: usize,
    pub best_songs: Vec<Rank>,
    pub best_artists: Vec<Rank>,
    pub hours: [u64; HOURS],
}

#[derive(Default)]
pub struct Journal {
    file: Option<PathBuf>,
    listens: Vec<Listen>,
}

impl Journal {
    pub fn open(file: Option<PathBuf>) -> Self {
        let text = file
            .as_ref()
            .and_then(|file| fs::read_to_string(file).ok())
            .unwrap_or_default();
        let mut listens: Vec<Listen> = text
            .lines()
            .filter_map(|line| serde_json::from_str(line).ok())
            .collect();
        let excess = listens.len() > MOST + SPARE;
        if excess {
            listens.drain(..listens.len() - MOST);
        }
        let journal = Self { file, listens };
        if excess {
            let _ = journal.rewrite();
        }
        journal
    }

    pub fn add(&mut self, listen: Listen) {
        if let (Some(file), Ok(line)) = (&self.file, serde_json::to_string(&listen)) {
            let written = File::options().create(true).append(true).open(file);
            let _ = written.and_then(|mut file| writeln!(file, "{line}"));
        }
        self.listens.push(listen);
    }

    pub fn erase(&mut self) {
        self.listens.clear();
        if let Some(file) = &self.file {
            let _ = fs::remove_file(file);
        }
    }

    fn rewrite(&self) -> io::Result<()> {
        let Some(path) = &self.file else {
            return Ok(());
        };
        let mut text = String::new();
        for listen in &self.listens {
            text.push_str(&serde_json::to_string(listen)?);
            text.push('\n');
        }
        fs::write(path, text)
    }

    pub fn recent(&self, most: usize) -> Vec<Song> {
        let mut seen = HashSet::new();
        self.listens
            .iter()
            .rev()
            .filter(|listen| seen.insert(listen.uri.as_str()))
            .take(most)
            .map(Listen::song)
            .collect()
    }

    pub fn find(&self, uri: &str) -> Option<&Listen> {
        self.listens.iter().rev().find(|listen| listen.uri == uri)
    }

    pub fn summary(&self, days: Option<u64>, offset: i64) -> Summary {
        let start = days.map_or(0, |days| now().saturating_sub(days * DAY));
        let kept = || self.listens.iter().filter(|listen| listen.at >= start);
        let mut summary = Summary {
            seconds: kept().map(|listen| listen.seconds).sum(),
            ..Summary::default()
        };
        let mut calendar = BTreeMap::new();
        for listen in kept() {
            let local = listen.at.saturating_add_signed(offset);
            let hour = usize::try_from(local % DAY / HOUR).unwrap_or_default();
            summary.hours[hour] += listen.seconds;
            *calendar.entry(local / DAY).or_insert(0) += listen.seconds;
        }
        summary.days = calendar.len();
        let songs = ranked(kept(), |listen| listen.uri.as_str());
        let artists = ranked(kept(), Listen::lead);
        summary.songs = songs.len();
        summary.artists = artists.len();
        summary.best_songs = songs.into_iter().take(RANKED).collect();
        summary.best_artists = artists.into_iter().take(RANKED).collect();
        summary
    }
}

fn ranked<'a>(
    listens: impl Iterator<Item = &'a Listen>,
    key: impl Fn(&'a Listen) -> &'a str,
) -> Vec<Rank> {
    let mut found: HashMap<&str, Rank> = HashMap::new();
    for listen in listens {
        let rank = found.entry(key(listen)).or_insert_with(|| Rank {
            listen: listen.clone(),
            count: 0,
            seconds: 0,
        });
        rank.count += 1;
        rank.seconds += listen.seconds;
        rank.listen.clone_from(listen);
    }
    let mut ranks: Vec<Rank> = found.into_values().collect();
    ranks.sort_by(|one, two| {
        (two.count, two.seconds, &one.listen.title).cmp(&(
            one.count,
            one.seconds,
            &two.listen.title,
        ))
    });
    ranks
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn playing(uri: &str, playing: bool) -> Playback {
        Playback {
            uri: uri.to_owned(),
            title: uri.to_owned(),
            artists: "Nova, Kaito".to_owned(),
            playing,
            ..Playback::default()
        }
    }

    #[test]
    fn only_the_time_really_heard_counts() {
        let start = Instant::now();
        let at = |seconds| start + Duration::from_secs(seconds);
        let mut watch = Stopwatch::default();
        assert!(watch.follow(&playing("a", true), start).is_none());
        assert!(watch.follow(&playing("a", false), at(40)).is_none());
        assert!(watch.follow(&playing("a", true), at(400)).is_none());
        let heard = watch.follow(&playing("b", true), at(410));
        assert_eq!(
            heard.map(|listen| (listen.uri, listen.seconds)),
            Some(("a".to_owned(), 50))
        );
        assert!(watch.follow(&playing("c", true), at(420)).is_none());
    }

    #[test]
    fn advertisements_are_never_written() {
        let start = Instant::now();
        let mut watch = Stopwatch::default();
        let advertisement = Playback {
            program: Program::Advertisement,
            ..playing("", true)
        };
        watch.follow(&advertisement, start);
        let heard = watch.follow(&playing("a", true), start + Duration::from_mins(2));
        assert!(heard.is_none());
    }

    #[test]
    fn the_favourites_come_first() {
        let mut journal = Journal::default();
        for (uri, artists) in [("a", "Nova"), ("b", "Kaito, Nova"), ("b", "Kaito")] {
            journal.add(Listen {
                at: now(),
                seconds: 60,
                uri: uri.to_owned(),
                title: uri.to_owned(),
                artists: artists.to_owned(),
                ..Listen::default()
            });
        }
        let summary = journal.summary(Some(7), 0);
        assert_eq!(
            (summary.songs, summary.artists, summary.seconds),
            (2, 2, 180)
        );
        assert_eq!(summary.hours.iter().sum::<u64>(), 180);
        assert_eq!(summary.best_songs.first().map(|rank| rank.count), Some(2));
        assert_eq!(
            summary.best_artists.first().map(|rank| rank.listen.lead()),
            Some("Kaito")
        );
        assert_eq!(journal.recent(10).len(), 2);
    }
}
