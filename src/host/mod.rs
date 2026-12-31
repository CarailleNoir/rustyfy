#[cfg(not(any(windows, target_os = "macos")))]
mod absent;
#[cfg(windows)]
mod claims;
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
mod windows;

use std::fmt;
use std::io;

#[cfg(not(any(windows, target_os = "macos")))]
use absent as platform;
#[cfg(target_os = "macos")]
use macos as platform;
#[cfg(windows)]
use windows as platform;

#[cfg(windows)]
pub use media::MediaPanel;
#[cfg(not(windows))]
pub use plain::{
    Ear, Instance, MediaPanel, Taskbar, hide_console, set_startup, starts_with_session,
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
pub use windows::{Instance, hide_console};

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
