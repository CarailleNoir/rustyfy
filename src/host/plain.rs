use std::fs::{File, TryLockError};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::Receiver;
use std::thread;
use std::time::{Duration, Instant};

use crate::mixer::{Mixer, Order, Report};

use super::{HostError, MediaKey, Poster, Store, WebNews};

#[cfg(target_os = "macos")]
const COPIERS: [&[&str]; 1] = [&["pbcopy"]];
#[cfg(target_os = "macos")]
const PASTERS: [&[&str]; 1] = [&["pbpaste"]];
#[cfg(not(target_os = "macos"))]
const COPIERS: [&[&str]; 2] = [&["wl-copy"], &["xclip", "-selection", "clipboard"]];
#[cfg(not(target_os = "macos"))]
const PASTERS: [&[&str]; 2] = [&["wl-paste"], &["xclip", "-selection", "clipboard", "-o"]];

#[cfg(target_os = "macos")]
const PICKERS: [&[&str]; 1] = [&[
    "osascript",
    "-e",
    "POSIX path of (choose file of type {\"public.jpeg\", \"public.png\"})",
]];
#[cfg(not(target_os = "macos"))]
const PICKERS: [&[&str]; 2] = [
    &[
        "zenity",
        "--file-selection",
        "--file-filter=*.jpg *.jpeg *.png",
    ],
    &["kdialog", "--getopenfilename", ".", "*.jpg *.jpeg *.png"],
];
const LOCK: &str = "instance.lock";
const LOCK_POLL: Duration = Duration::from_millis(100);

pub struct Instance {
    _lock: Option<File>,
}

impl Instance {
    pub fn acquire(_: &str, patience: Duration) -> Result<Option<Self>, HostError> {
        let Some(store) = Store::locate() else {
            return Ok(Some(Self { _lock: None }));
        };
        let lock = File::create(store.file(LOCK))
            .map_err(|error| HostError::System("verrou d’instance", error))?;
        let deadline = Instant::now() + patience;
        while let Err(TryLockError::WouldBlock) = lock.try_lock() {
            if Instant::now() >= deadline {
                return Ok(None);
            }
            thread::sleep(LOCK_POLL);
        }
        Ok(Some(Self { _lock: Some(lock) }))
    }
}

pub const EQUALIZER: bool = false;

pub fn has_rival() -> bool {
    false
}

pub fn remove_rival() -> Result<(), HostError> {
    Ok(())
}

pub fn mix(_: impl Fn() -> Vec<u32>, orders: &Receiver<Order>, _: Mixer<'_>, _: impl Fn(Report)) {
    while orders
        .recv()
        .is_ok_and(|order| !matches!(order, Order::Stop))
    {}
}

pub struct Ear;

impl Ear {
    pub fn open() -> Option<Self> {
        None
    }

    pub fn hears(&self, _: &[u32]) -> bool {
        true
    }

    pub fn is_sounding(&self, _: &[u32]) -> bool {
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

pub fn pick_picture(_: Option<isize>) -> Option<PathBuf> {
    PICKERS.iter().find_map(|picker| {
        let output = tool(picker)?.output().ok()?;
        let chosen = String::from_utf8(output.stdout).ok()?;
        let chosen = chosen.trim_end();
        (!chosen.is_empty()).then(|| PathBuf::from(chosen))
    })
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
