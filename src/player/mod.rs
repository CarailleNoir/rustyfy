mod bans;
mod clock;
mod sequence;
mod worker;

use std::path::PathBuf;
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::mixer::Report;
use crate::spotify::{Outlet, Repeat, Song};

pub use bans::{Ban, Bans};
pub use worker::{milliseconds, run};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Moment {
    pub uri: String,
    pub position_ms: u64,
}

#[derive(Debug)]
pub enum Command {
    PlayContext {
        context: Context,
        first: Option<Box<Song>>,
    },
    PlaySong {
        songs: Arc<[Song]>,
        index: usize,
        context: Context,
    },
    PlayQueued {
        songs: Arc<[Song]>,
        index: usize,
    },
    Enqueue(Box<Song>),
    PlayNext(Box<Song>),
    Unqueue {
        rank: usize,
        uri: String,
    },
    Rearrange {
        from: usize,
        to: usize,
        uri: String,
    },
    Ban(Arc<Bans>),
    ShowQueue,
    Toggle,
    SetPlaying(bool),
    Next,
    Previous,
    Seek(u64),
    SetVolume(f32),
    PlayOn(String),
    ShowOutlets,
    ToggleShuffle,
    CycleRepeat,
    SavedChanged {
        uri: String,
        saved: bool,
    },
    SkipSilent(bool),
    LimitMemory(usize),
    LimitCache(u32),
    EmptyCache,
    Recall(Moment),
    RefreshEngine(bool),
    LogIn,
    LogOut,
    Retry,
    KeepRival,
    RemoveRival,
    Quit,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Context {
    pub uri: String,
    pub name: String,
}

#[derive(Debug)]
pub enum Event {
    Installing(u8),
    Installed(PathBuf),
    Ready,
    LoginRequired,
    LoginOpened,
    Playback(Box<Playback>),
    Queue {
        songs: Vec<Song>,
        movable: bool,
    },
    Outlets {
        outlets: Vec<Outlet>,
        awaited: Option<String>,
    },
    Upcoming(String),
    Sound(Report),
    Ended,
    Memory(usize),
    Failure(String),
    Rival,
    Unavailable(String),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Program {
    #[default]
    Music,
    Advertisement,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Playback {
    pub uri: String,
    pub title: String,
    pub artists: Vec<String>,
    pub artist_uri: Option<String>,
    pub album: String,
    pub context: Context,
    pub cover: Option<String>,
    pub duration_ms: u64,
    pub position_ms: Option<u64>,
    pub playing: bool,
    pub program: Program,
    pub saved: bool,
    pub shuffle: bool,
    pub repeat: Repeat,
    pub volume: Option<f32>,
}

impl Command {
    pub(crate) fn starts_something(&self) -> bool {
        matches!(
            self,
            Self::PlayContext { .. } | Self::PlaySong { .. } | Self::PlayQueued { .. }
        )
    }

    fn can_wait(&self) -> bool {
        self.starts_something()
            || matches!(
                self,
                Self::Toggle
                    | Self::SetPlaying(_)
                    | Self::SetVolume(_)
                    | Self::Enqueue(_)
                    | Self::PlayNext(_)
            )
    }
}

impl Playback {
    pub fn credits(&self) -> String {
        self.artists.join(", ")
    }
}
