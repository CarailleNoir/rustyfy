#[cfg(not(any(windows, target_os = "macos")))]
mod absent;
mod cache;
#[cfg(windows)]
mod claims;
#[cfg(windows)]
mod desk;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(windows)]
mod media;
#[cfg(not(windows))]
mod plain;
#[cfg(windows)]
mod registry;
#[cfg(windows)]
mod signature;
#[cfg(windows)]
mod sound;
#[cfg(windows)]
mod startup;
mod store;
#[cfg(windows)]
mod taskbar;
#[cfg(windows)]
mod web;
#[cfg(windows)]
mod windows;

use std::fmt;
use std::io;

#[cfg(not(any(windows, target_os = "macos")))]
use absent as platform;
#[cfg(target_os = "macos")]
use macos as platform;
#[cfg(windows)]
use windows as platform;

pub use cache::{music as music_folder, used as cache_used};
#[cfg(windows)]
pub use desk::{PICTURES_AVAILABLE, clock_offset, copy, open, pasted, pick_picture, take_focus};
#[cfg(windows)]
pub use media::MediaPanel;
#[cfg(not(windows))]
pub use plain::{
    Ear, Frame, Instance, MediaPanel, PICTURES_AVAILABLE, Taskbar, WebPanel, clock_offset, copy,
    hide_console, memory_of, open, pasted, pick_picture, set_startup, starts_with_session,
    take_focus,
};
pub use platform::{Engine, forget_login};
#[cfg(windows)]
pub use sound::Ear;
#[cfg(windows)]
pub use startup::{set_startup, starts_with_session};
pub use store::{RESOURCES, Store};
#[cfg(windows)]
pub use taskbar::Taskbar;
#[cfg(windows)]
pub use web::{Frame, WebPanel};
#[cfg(windows)]
pub use windows::{Instance, hide_console, memory_of};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Appearance {
    Hidden,
    Visible,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(windows), allow(dead_code))]
pub enum MediaKey {
    Play,
    Pause,
    Toggle,
    Next,
    Previous,
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(windows), allow(dead_code))]
pub enum WebNews {
    Loading(String),
    Loaded,
    Failed(String),
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Poster {
    pub title: String,
    pub artists: String,
    pub cover: Option<String>,
    pub playing: bool,
    pub controllable: bool,
}

#[derive(Debug)]
pub enum HostError {
    MissingEngine,
    #[cfg_attr(not(windows), allow(dead_code))]
    Untrusted,
    #[cfg_attr(any(windows, target_os = "macos"), allow(dead_code))]
    Unsupported,
    Download(String),
    System(&'static str, io::Error),
}

#[cfg(windows)]
impl HostError {
    fn last(action: &'static str) -> Self {
        Self::System(action, io::Error::last_os_error())
    }
}

impl fmt::Display for HostError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingEngine => formatter.write_str("Le moteur de lecture est incomplet"),
            Self::Untrusted => {
                formatter.write_str("Le fichier reçu n’est pas signé par Spotify, il est refusé")
            }
            Self::Unsupported => {
                formatter.write_str("La lecture n’est pas encore disponible sur ce système")
            }
            Self::Download(reason) => write!(formatter, "Téléchargement impossible : {reason}"),
            Self::System(action, error) => write!(formatter, "{action} : {error}"),
        }
    }
}

impl std::error::Error for HostError {}
