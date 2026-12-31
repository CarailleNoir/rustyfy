use std::io::Read;
use std::sync::mpsc::Receiver;
use std::time::Duration;

use serde::Deserialize;

const ADDRESS: &str = "https://lrclib.net/api";
const TIMEOUT: Duration = Duration::from_secs(12);
const MAX_BYTES: u64 = 1024 * 1024;
const LENGTH_TOLERANCE: f64 = 4.0;

#[derive(Clone, Debug)]
pub struct Request {
    pub uri: String,
    pub title: String,
    pub artist: String,
    pub duration_ms: u64,
}

#[derive(Debug)]
pub struct Lyrics {
    pub uri: String,
    pub lines: Vec<Line>,
    pub synced: bool,
    pub reachable: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    pub start_ms: u32,
    pub text: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Entry {
    #[serde(default)]
    track_name: String,
    #[serde(default)]
    artist_name: String,
    #[serde(default)]
    duration: f64,
    synced_lyrics: Option<String>,
    plain_lyrics: Option<String>,
}

impl Entry {
    fn matches(&self, request: &Request) -> bool {
        let title = letters(bare_title(&request.title));
        let artist = letters(&request.artist);
        letters(&self.track_name).contains(&title) && letters(&self.artist_name).contains(&artist)
    }
}

pub fn run(requests: &Receiver<Request>, deliver: impl Fn(Lyrics)) {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(TIMEOUT))
        .https_only(true)
        .build()
        .into();
    while let Ok(mut request) = requests.recv() {
        while let Ok(newer) = requests.try_recv() {
            request = newer;
        }
        let answer = search(&agent, &request);
        let reachable = answer.is_some();
        let seconds = Duration::from_millis(request.duration_ms).as_secs_f64();
        let entry = answer.and_then(|mut entries| {
            entries.retain(|entry| entry.matches(&request));
            closest(entries, seconds)
        });
        let synced = entry
            .as_ref()
            .and_then(|entry| entry.synced_lyrics.as_deref())
            .map(parse)
            .filter(|lines| !lines.is_empty());
        let is_synced = synced.is_some();
        let lines = synced
            .or_else(|| {
                entry
                    .and_then(|entry| entry.plain_lyrics)
                    .map(|text| plain(&text))
            })
            .unwrap_or_default();
        deliver(Lyrics {
            uri: request.uri,
            lines,
            synced: is_synced,
            reachable,
        });
    }
}

fn search(agent: &ureq::Agent, request: &Request) -> Option<Vec<Entry>> {
    let mut bytes = Vec::new();
    agent
        .get(format!("{ADDRESS}/search"))
        .query("track_name", bare_title(&request.title))
        .query("artist_name", &request.artist)
        .call()
        .ok()?
        .into_body()
        .into_reader()
        .take(MAX_BYTES)
        .read_to_end(&mut bytes)
        .ok()?;
    serde_json::from_slice(&bytes).ok()
}

fn closest(entries: Vec<Entry>, seconds: f64) -> Option<Entry> {
    let distance = |entry: &Entry| (entry.duration - seconds).abs();
    let rank = |entry: &Entry| {
        let timed = entry.synced_lyrics.is_some() && distance(entry) <= LENGTH_TOLERANCE;
        (!timed, distance(entry))
    };
    let mut best = entries.into_iter().min_by(|left, right| {
        let (left, right) = (rank(left), rank(right));
        left.0.cmp(&right.0).then(left.1.total_cmp(&right.1))
    })?;
    if distance(&best) > LENGTH_TOLERANCE {
        best.synced_lyrics = None;
    }
    Some(best)
}

fn bare_title(title: &str) -> &str {
    title
        .split(['(', '['])
        .next()
        .map(str::trim)
        .filter(|bare| !bare.is_empty())
        .unwrap_or(title)
}

fn letters(text: &str) -> String {
    text.chars()
        .filter(|letter| letter.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

fn plain(text: &str) -> Vec<Line> {
    text.lines()
        .map(|line| Line {
            start_ms: 0,
            text: line.trim().to_owned(),
        })
        .collect()
}

fn parse(text: &str) -> Vec<Line> {
    text.lines().filter_map(parse_line).collect()
}

fn parse_line(line: &str) -> Option<Line> {
    let (stamp, text) = line.strip_prefix('[')?.split_once(']')?;
    let (minutes, rest) = stamp.split_once(':')?;
    let (seconds, fraction) = rest.split_once('.').unwrap_or((rest, "0"));
    let minutes: u32 = minutes.parse().ok()?;
    let seconds: u32 = seconds.parse().ok()?;
    let milliseconds: u32 = format!("{fraction:0<3}").get(..3)?.parse().ok()?;
    Some(Line {
        start_ms: (minutes * 60 + seconds) * 1000 + milliseconds,
        text: text.trim().to_owned(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stamps_become_milliseconds() {
        let lines = parse("[00:17.12] Un\n[01:02.5]Deux\n[ar:moi]\nrien");
        let expected = [(17_120, "Un"), (62_500, "Deux")].map(|(start_ms, text)| Line {
            start_ms,
            text: text.to_owned(),
        });
        assert_eq!(lines, expected);
    }

    #[test]
    fn timing_is_dropped_when_the_length_differs() {
        let entry = Entry {
            track_name: "Titre".to_owned(),
            artist_name: "Moi".to_owned(),
            duration: 200.0,
            synced_lyrics: Some("[00:01.00]a".to_owned()),
            plain_lyrics: Some("a".to_owned()),
        };
        let found = closest(vec![entry], 120.0);
        assert!(found.is_some_and(|entry| entry.synced_lyrics.is_none()));
    }

    #[test]
    fn titles_lose_their_suffix() {
        assert_eq!(bare_title("Low (feat. T-Pain)"), "Low");
        assert_eq!(bare_title("(Intro)"), "(Intro)");
    }
}
