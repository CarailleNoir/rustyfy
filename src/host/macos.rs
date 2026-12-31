use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use super::cache::Cache;
use super::{Appearance, HostError};

#[cfg(target_arch = "aarch64")]
pub const DOWNLOAD: &str = "https://download.scdn.co/SpotifyARM64.dmg";
#[cfg(not(target_arch = "aarch64"))]
pub const DOWNLOAD: &str = "https://download.scdn.co/Spotify.dmg";
pub const PACKAGE: &str = "engine.dmg";
pub const CLIENT: &str = "Spotify.app/Contents/MacOS/spotify_cli";
pub const RESOURCES: &str = "Spotify.app/Contents/Resources/Apps/xpui.spa";
pub const AVAILABLE: bool = true;

const APPLICATION: &str = "Spotify.app";
const PROCESS: &str = "Spotify.app/Contents/MacOS/Spotify";
const PUBLISHER: &str = "=anchor apple generic and certificate leaf[subject.OU] = \"2FNC3A47ZF\"";
const PREFERENCES: &str = "Library/Application Support/Spotify/prefs";
const CACHE: &str = "Library/Caches/com.spotify.client";
const LOGIN_KEYS: &str = "autologin.";
const LIGHT_ARGUMENTS: [&str; 4] = [
    "--disable-gpu",
    "--disable-gpu-compositing",
    "--renderer-process-limit=1",
    "--process-per-site",
];
const HIDDEN_ARGUMENTS: [&str; 2] = ["--minimized", "--blink-settings=scriptEnabled=false"];
const CLOSE_TIMEOUT: Duration = Duration::from_secs(8);
const CLOSE_POLL: Duration = Duration::from_millis(200);

pub struct Engine {
    directory: PathBuf,
    cache: Cache,
}

impl Engine {
    pub fn launch(directory: &Path, cache_limit: u32) -> Result<Self, HostError> {
        if !directory.join(PROCESS).is_file() {
            return Err(HostError::MissingEngine);
        }
        run(Command::new("osascript").args(["-e", "quit app \"Spotify\""]))?;
        let engine = Self {
            directory: directory.to_owned(),
            cache: Cache::new(cache_limit),
        };
        engine.wait_for_exit();
        engine.relaunch(Appearance::Hidden)?;
        Ok(engine)
    }

    pub fn is_running(&self) -> bool {
        !self.processes().is_empty()
    }

    pub fn memory(&self) -> usize {
        let own = std::process::id();
        let processes: Vec<String> = self
            .processes()
            .into_iter()
            .chain([own])
            .map(|id| id.to_string())
            .collect();
        output(Command::new("ps").args(["-o", "rss=", "-p", &processes.join(",")]))
            .lines()
            .filter_map(|line| line.trim().parse::<usize>().ok())
            .map(|kibibytes| kibibytes * 1024)
            .sum()
    }

    pub fn release_unused_memory(&self) {}

    pub fn give_back_claims(&self) {}

    pub fn cache(&self) -> &Cache {
        &self.cache
    }

    pub fn shut_down(&self) {
        for id in self.processes() {
            let _ = run(Command::new("kill").arg(id.to_string()));
        }
        self.wait_for_exit();
    }

    pub fn relaunch(&self, appearance: Appearance) -> Result<(), HostError> {
        self.cache.tidy();
        let mut command = Command::new("open");
        command.arg("-n");
        if appearance == Appearance::Hidden {
            command.args(["-g", "-j"]);
        }
        command
            .arg("-a")
            .arg(self.directory.join(APPLICATION))
            .arg("--args")
            .args(LIGHT_ARGUMENTS);
        if appearance == Appearance::Hidden {
            command.args(HIDDEN_ARGUMENTS);
        }
        run(&mut command).map(drop)
    }

    pub fn processes(&self) -> Vec<u32> {
        let application = self.directory.join(APPLICATION);
        output(Command::new("pgrep").arg("-f").arg(application))
            .lines()
            .filter_map(|line| line.trim().parse().ok())
            .collect()
    }

    fn wait_for_exit(&self) {
        let deadline = Instant::now() + CLOSE_TIMEOUT;
        while self.is_running() && Instant::now() < deadline {
            thread::sleep(CLOSE_POLL);
        }
    }
}

pub fn data_directory() -> Option<PathBuf> {
    home().map(|home| home.join("Library/Application Support"))
}

pub fn cache_directory() -> Option<PathBuf> {
    home().map(|home| home.join(CACHE))
}

pub fn preferences() -> Option<PathBuf> {
    home().map(|home| home.join(PREFERENCES))
}

pub fn unpack(package: &Path, destination: &Path) -> Result<(), HostError> {
    let volume = destination.join("volume");
    let attached = run(Command::new("hdiutil")
        .args(["attach", "-nobrowse", "-readonly", "-mountpoint"])
        .arg(&volume)
        .arg(package))?;
    if !attached {
        return Err(HostError::MissingEngine);
    }
    let copied = install(&volume.join(APPLICATION), &destination.join(APPLICATION));
    run(Command::new("hdiutil").arg("detach").arg(&volume))?;
    let _ = fs::remove_dir(&volume);
    copied
}

pub fn forget_login() -> Result<(), HostError> {
    let Some(preferences) = preferences() else {
        return Ok(());
    };
    let failure = |error| HostError::System("déconnexion", error);
    let text = fs::read_to_string(&preferences).map_err(failure)?;
    let kept: String = text
        .split_inclusive('\n')
        .filter(|line| !line.starts_with(LOGIN_KEYS))
        .collect();
    fs::write(&preferences, kept).map_err(failure)
}

fn install(source: &Path, destination: &Path) -> Result<(), HostError> {
    let trusted = run(Command::new("codesign")
        .args(["--verify", "--deep", "--strict", "-R", PUBLISHER])
        .arg(source))?;
    if !trusted {
        return Err(HostError::Untrusted);
    }
    if run(Command::new("ditto").arg(source).arg(destination))? {
        Ok(())
    } else {
        Err(HostError::MissingEngine)
    }
}

fn home() -> Option<PathBuf> {
    std::env::var_os("HOME").map(PathBuf::from)
}

fn run(command: &mut Command) -> Result<bool, HostError> {
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|status| status.success())
        .map_err(|error| HostError::System("commande système", error))
}

fn output(command: &mut Command) -> String {
    command
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .map(|output| String::from_utf8_lossy(&output.stdout).into_owned())
        .unwrap_or_default()
}
