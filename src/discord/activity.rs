use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use super::APPLICATION;
use crate::spotify::web_link;

const LISTENING_TO: u8 = 2;
const LONGEST_LINE: usize = 128;
const LONGEST_LABEL: usize = 32;
const FILLER: char = '\u{200b}';
const DRIFT: u64 = 2;
const FIRST_LINE: &str = "{titre}";
const SECOND_LINE: &str = "{artiste}";
const PAUSED: &str = "En pause";
const NEVER: u64 = 4_102_444_800;
const LINK_LABEL: &str = "Écouter sur Spotify";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Headline {
    Application,
    #[default]
    First,
    Second,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Style {
    pub enabled: bool,
    pub headline: Headline,
    pub first_line: String,
    pub second_line: String,
    pub cover: bool,
    pub progress: bool,
    pub when_paused: bool,
    pub link: bool,
    pub link_label: String,
    pub application: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Listening {
    pub title: String,
    pub artists: String,
    pub playlist: String,
    pub uri: String,
    pub cover: Option<String>,
    pub duration: Duration,
    pub position: Option<Duration>,
    pub playing: bool,
    pub at: SystemTime,
}

impl Default for Style {
    fn default() -> Self {
        Self {
            enabled: false,
            headline: Headline::default(),
            first_line: FIRST_LINE.to_owned(),
            second_line: SECOND_LINE.to_owned(),
            cover: true,
            progress: true,
            when_paused: false,
            link: true,
            link_label: LINK_LABEL.to_owned(),
            application: String::new(),
        }
    }
}

impl Default for Listening {
    fn default() -> Self {
        Self {
            title: "Titre en cours".to_owned(),
            artists: "Artiste".to_owned(),
            playlist: "Playlist".to_owned(),
            uri: String::new(),
            cover: None,
            duration: Duration::ZERO,
            position: None,
            playing: false,
            at: UNIX_EPOCH,
        }
    }
}

impl Style {
    pub fn application(&self) -> &str {
        let own = self.application.trim();
        if is_identifier(own) { own } else { APPLICATION }
    }

    pub fn first(&self, listening: &Listening) -> String {
        fill(or(&self.first_line, FIRST_LINE), listening)
    }

    pub fn second(&self, listening: &Listening) -> String {
        fill(or(&self.second_line, SECOND_LINE), listening)
    }

    pub fn label(&self) -> String {
        shortened(or(&self.link_label, LINK_LABEL), LONGEST_LABEL)
    }

    pub fn activity(&self, listening: &Listening) -> Option<Value> {
        if !listening.playing && !self.when_paused {
            return None;
        }
        let mut activity = Map::new();
        activity.insert("type".into(), json!(LISTENING_TO));
        activity.insert(
            "status_display_type".into(),
            json!(match self.headline {
                Headline::Application => 0,
                Headline::Second => 1,
                Headline::First => 2,
            }),
        );
        activity.insert("details".into(), json!(padded(&self.first(listening))));
        let second = self.second(listening);
        let state = if listening.playing {
            second
        } else {
            shortened(&format!("{PAUSED} • {second}"), LONGEST_LINE)
        };
        activity.insert("state".into(), json!(padded(&state)));
        let span = if listening.playing {
            listening.span().filter(|_| self.progress)
        } else {
            Some(listening.frozen_span())
        };
        if let Some((start, end)) = span {
            activity.insert("timestamps".into(), json!({ "start": start, "end": end }));
        }
        if self.cover
            && let Some(cover) = &listening.cover
        {
            activity.insert("assets".into(), json!({ "large_image": cover }));
        }
        if self.link
            && let Some(url) = web_link(&listening.uri)
        {
            activity.insert(
                "buttons".into(),
                json!([{ "label": self.label(), "url": url }]),
            );
        }
        Some(Value::Object(activity))
    }
}

impl Listening {
    fn span(&self) -> Option<(u64, u64)> {
        let position = self.position.filter(|_| self.playing)?;
        let start = self
            .at
            .duration_since(UNIX_EPOCH)
            .ok()?
            .checked_sub(position)?;
        (!self.duration.is_zero()).then(|| (start.as_secs(), (start + self.duration).as_secs()))
    }

    fn frozen_span(&self) -> (u64, u64) {
        (NEVER, NEVER + self.duration.as_secs().max(1))
    }
}

pub fn is_same(known: &Value, wanted: &Value) -> bool {
    let start = |activity: &Value| activity["timestamps"]["start"].as_u64();
    let rest = |activity: &Value| {
        let mut rest = activity.clone();
        if let Some(fields) = rest.as_object_mut() {
            fields.remove("timestamps");
        }
        rest
    };
    let steady = match (start(known), start(wanted)) {
        (Some(known), Some(wanted)) => known.abs_diff(wanted) <= DRIFT,
        (known, wanted) => known == wanted,
    };
    steady && rest(known) == rest(wanted)
}

fn is_identifier(text: &str) -> bool {
    (17..=20).contains(&text.len()) && text.bytes().all(|byte| byte.is_ascii_digit())
}

fn or<'a>(text: &'a str, standard: &'a str) -> &'a str {
    if text.trim().is_empty() {
        standard
    } else {
        text
    }
}

fn fill(pattern: &str, listening: &Listening) -> String {
    let filled = pattern
        .replace("{titre}", &listening.title)
        .replace("{artiste}", &listening.artists)
        .replace("{playlist}", &listening.playlist);
    shortened(filled.trim(), LONGEST_LINE)
}

fn shortened(text: &str, longest: usize) -> String {
    if text.encode_utf16().count() <= longest {
        return text.to_owned();
    }
    let mut kept = String::new();
    let mut length = 1;
    for letter in text.chars() {
        length += letter.len_utf16();
        if length > longest {
            break;
        }
        kept.push(letter);
    }
    kept.push('…');
    kept
}

fn padded(text: &str) -> String {
    let mut text = text.to_owned();
    while text.chars().count() < 2 {
        text.push(FILLER);
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    fn song() -> Listening {
        Listening {
            title: "X".to_owned(),
            artists: "Ninho".to_owned(),
            uri: "spotify:track:abc".to_owned(),
            cover: Some("https://i.scdn.co/image/a".to_owned()),
            duration: Duration::from_mins(3),
            position: Some(Duration::from_secs(10)),
            playing: true,
            at: UNIX_EPOCH + Duration::from_secs(1000),
            ..Listening::default()
        }
    }

    #[test]
    fn a_song_becomes_an_activity() -> Result<(), &'static str> {
        let activity = Style::default().activity(&song()).ok_or("rien")?;
        assert_eq!(activity["details"], "X\u{200b}");
        assert_eq!(activity["state"], "Ninho");
        assert_eq!(activity["timestamps"]["start"], 990);
        assert_eq!(activity["timestamps"]["end"], 1170);
        assert_eq!(
            activity["buttons"][0]["url"],
            "https://open.spotify.com/track/abc"
        );
        Ok(())
    }

    #[test]
    fn a_pause_hides_the_activity_unless_asked() {
        let paused = Listening {
            playing: false,
            ..song()
        };
        assert!(Style::default().activity(&paused).is_none());
        let style = Style {
            when_paused: true,
            ..Style::default()
        };
        let shown = style.activity(&paused).unwrap_or_default();
        assert_eq!(shown["timestamps"]["start"], NEVER);
        assert_eq!(shown["timestamps"]["end"], NEVER + 180);
        assert_eq!(shown["state"], "En pause • Ninho");
    }

    #[test]
    fn small_drifts_are_not_sent_again() {
        let style = Style::default();
        let later = Listening {
            at: UNIX_EPOCH + Duration::from_secs(1021),
            position: Some(Duration::from_secs(30)),
            ..song()
        };
        let sought = Listening {
            position: Some(Duration::from_secs(90)),
            ..song()
        };
        let first = style.activity(&song()).unwrap_or_default();
        assert!(is_same(&first, &style.activity(&later).unwrap_or_default()));
        assert!(!is_same(
            &first,
            &style.activity(&sought).unwrap_or_default()
        ));
        assert!(!is_same(&first, &Value::Null));
    }

    #[test]
    fn long_lines_are_cut() {
        let line = shortened(&"é".repeat(300), LONGEST_LINE);
        assert_eq!(line.chars().count(), LONGEST_LINE);
        assert!(line.ends_with('…'));
    }

    #[test]
    fn only_real_identifiers_are_used() {
        let named = |application: &str| Style {
            application: application.to_owned(),
            ..Style::default()
        };
        assert_eq!(
            named(" 123456789012345678 ").application(),
            "123456789012345678"
        );
        assert_eq!(named("bonjour").application(), APPLICATION);
    }
}
