use std::process::Command;

use super::{HostError, MediaKey, Poster};

pub struct Instance;

impl Instance {
    #[allow(clippy::unnecessary_wraps)]
    pub fn acquire(_: &str) -> Result<Option<Self>, HostError> {
        Ok(Some(Self))
    }
}

pub struct Ear;

impl Ear {
    pub fn open() -> Option<Self> {
        None
    }

    pub fn hears(&self, _: &[u32]) -> bool {
        true
    }
}

pub struct MediaPanel;

impl MediaPanel {
    pub fn attach(_: isize, _: impl Fn(MediaKey) + Send + 'static) -> Option<Self> {
        None
    }

    pub fn show(&mut self, _: Poster) {}
}

pub struct Taskbar;

impl Taskbar {
    pub fn attach(_: isize, _: impl Fn(MediaKey) + 'static) -> Option<Self> {
        None
    }

    pub fn show(&self, _: &Poster) {}
}

pub fn hide_console(_: &mut Command) {}

pub fn starts_with_session() -> bool {
    false
}

pub fn set_startup(_: bool) {}
