use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

use super::{HostError, MediaKey, Poster, WebNews};

pub const PICTURES_AVAILABLE: bool = false;

#[cfg(target_os = "macos")]
const COPIERS: [&[&str]; 1] = [&["pbcopy"]];
#[cfg(target_os = "macos")]
const PASTERS: [&[&str]; 1] = [&["pbpaste"]];
#[cfg(not(target_os = "macos"))]
const COPIERS: [&[&str]; 2] = [&["wl-copy"], &["xclip", "-selection", "clipboard"]];
#[cfg(not(target_os = "macos"))]
const PASTERS: [&[&str]; 2] = [&["wl-paste"], &["xclip", "-selection", "clipboard", "-o"]];

pub struct Instance;

impl Instance {
    #[allow(clippy::unnecessary_wraps)]
    pub fn acquire(_: &str, _: Duration) -> Result<Option<Self>, HostError> {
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

pub fn clock_offset() -> i64 {
    let written = Command::new("date").arg("+%z").output();
    written
        .ok()
        .and_then(|output| String::from_utf8(output.stdout).ok())
        .and_then(|text| text.trim().parse::<i64>().ok())
        .map_or(0, |zone| (zone / 100 * 60 + zone % 100) * 60)
}

pub fn hide_console(_: &mut Command) {}

pub fn starts_with_session() -> bool {
    false
}

pub fn set_startup(_: bool) {}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Frame {
    pub left: i32,
    pub top: i32,
    pub width: i32,
    pub height: i32,
}

pub enum WebPanel {}

impl WebPanel {
    pub const AVAILABLE: bool = false;

    pub fn open(_: isize, _: &Path, _: &str, _: impl Fn(WebNews) + 'static) -> Option<Self> {
        None
    }

    pub fn place(&self, _: Frame) {
        match *self {}
    }

    pub fn reload(&self) {
        match *self {}
    }

    pub fn processes(&self) -> Vec<u32> {
        match *self {}
    }
}

pub fn memory_of(_: &[u32]) -> usize {
    0
}

pub fn take_focus(_: isize) {}

pub fn open(place: &Path) -> bool {
    let opener = if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    Command::new(opener).arg(place).spawn().is_ok()
}

pub fn pick_picture(_: isize) -> Option<PathBuf> {
    None
}

pub fn copy(text: &str) -> bool {
    COPIERS.iter().any(|copier| give(copier, text).is_some())
}

pub fn pasted() -> Option<String> {
    PASTERS.iter().find_map(|paster| {
        let output = tool(paster)?.output().ok()?;
        output
            .status
            .success()
            .then(|| String::from_utf8_lossy(&output.stdout).into_owned())
    })
}

fn give(copier: &[&str], text: &str) -> Option<()> {
    let mut child = tool(copier)?.stdin(Stdio::piped()).spawn().ok()?;
    child.stdin.take()?.write_all(text.as_bytes()).ok()?;
    child.wait().ok()?.success().then_some(())
}

fn tool(words: &[&str]) -> Option<Command> {
    let (program, arguments) = words.split_first()?;
    let mut command = Command::new(program);
    command.args(arguments);
    Some(command)
}
