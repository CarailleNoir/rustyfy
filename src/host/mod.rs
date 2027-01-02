#[cfg(windows)]
mod booth;
mod cache;
#[cfg(windows)]
mod claims;
#[cfg(windows)]
mod com;
#[cfg(windows)]
mod desk;
#[cfg(windows)]
mod launch;
#[cfg(not(any(windows, target_os = "macos")))]
#[allow(clippy::unused_self)]
mod linux;
mod login;
#[cfg(target_os = "macos")]
#[allow(clippy::unused_self)]
mod macos;
#[cfg(windows)]
mod media;
#[cfg(not(windows))]
#[allow(clippy::unused_self)]
mod plain;
#[cfg(windows)]
mod registry;
#[cfg(windows)]
mod rival;
#[cfg(not(windows))]
mod session;
#[cfg(windows)]
mod signature;
#[cfg(windows)]
mod sound;
#[cfg(windows)]
mod startup;
mod store;
#[cfg(windows)]
mod taskbar;
#[cfg(test)]
mod trial;
#[cfg(windows)]
mod web;
#[cfg(windows)]
mod windows;

use std::fmt;
use std::io;

#[cfg(not(any(windows, target_os = "macos")))]
use linux as platform;
#[cfg(target_os = "macos")]
use macos as platform;
#[cfg(windows)]
use windows as platform;

#[cfg(windows)]
pub use booth::{EQUALIZER, mix};
pub use cache::{music as music_folder, used as cache_used};
#[cfg(windows)]
pub use desk::{clock_offset, copy, open, pasted, pick_picture, take_focus};
#[cfg(windows)]
pub use media::MediaPanel;
#[cfg(not(windows))]
pub use plain::{
    EQUALIZER, Ear, Frame, Instance, MediaPanel, Taskbar, WebPanel, clock_offset, copy, has_rival,
    memory_of, mix, open, pasted, pick_picture, remove_rival, take_focus,
};
pub use platform::{Engine, client, forget_login};
#[cfg(windows)]
pub use rival::{is_installed as has_rival, keeps_door, remove as remove_rival};
#[cfg(not(windows))]
pub use session::{set_startup, starts_with_session};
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
pub use windows::{Instance, memory_of};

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
    #[cfg_attr(not(any(windows, target_os = "macos")), allow(dead_code))]
    Untrusted,
    Unsupported,
    #[cfg_attr(not(windows), allow(dead_code))]
    Rival,
    #[cfg_attr(not(windows), allow(dead_code))]
    Crowded,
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
            Self::Rival => formatter.write_str(
                "Windows n’a pas voulu désinstaller Spotify. Retire-le dans Paramètres, Applications, puis réessaie",
            ),
            Self::Crowded => formatter.write_str(
                "Le lecteur n’a pas réussi à démarrer à côté du Spotify du Microsoft Store",
            ),
            Self::Download(reason) => write!(formatter, "Téléchargement impossible : {reason}"),
            Self::System(action, error) => write!(formatter, "{action} : {error}"),
        }
    }
}

impl std::error::Error for HostError {}
