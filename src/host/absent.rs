use std::path::{Path, PathBuf};

use super::cache::Cache;
use super::{Appearance, HostError};

pub const DOWNLOAD: &str = "";
pub const PACKAGE: &str = "engine";
pub const CLIENT: &str = "spotify_cli";
pub const RESOURCES: &str = "Apps/xpui.spa";
pub const AVAILABLE: bool = false;

const PERSONAL_DATA: &str = ".local/share";

pub enum Engine {}

impl Engine {
    pub fn launch(_: &Path, _: u32) -> Result<Self, HostError> {
        Err(HostError::Unsupported)
    }

    pub fn is_running(&self) -> bool {
        match *self {}
    }

    pub fn memory(&self) -> usize {
        match *self {}
    }

    pub fn release_unused_memory(&self) {
        match *self {}
    }

    pub fn cache(&self) -> &Cache {
        match *self {}
    }

    pub fn give_back_claims(&self) {
        match *self {}
    }

    pub fn shut_down(&self) {
        match *self {}
    }

    pub fn relaunch(&self, _: Appearance) -> Result<(), HostError> {
        match *self {}
    }

    pub fn processes(&self) -> Vec<u32> {
        match *self {}
    }
}

pub fn data_directory() -> Option<PathBuf> {
    let shared = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from);
    let personal = std::env::var_os("HOME").map(|home| PathBuf::from(home).join(PERSONAL_DATA));
    shared.or(personal).or_else(|| Some(std::env::temp_dir()))
}

pub fn cache_directory() -> Option<PathBuf> {
    None
}

pub fn preferences() -> Option<PathBuf> {
    None
}

pub fn unpack(_: &Path, _: &Path) -> Result<(), HostError> {
    Err(HostError::Unsupported)
}

pub fn forget_login() -> Result<(), HostError> {
    Err(HostError::Unsupported)
}
