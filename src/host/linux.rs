use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use super::cache::Cache;
use super::store::{Companion, FOLDER};
use super::{Appearance, HostError, login};

pub const DOWNLOAD: &str = "https://download.scdn.co/SpotifyFullSetupX64.exe";
pub const PACKAGE: &str = "engine.exe";
pub const CLIENT: &str = "spotify_cli.exe";
pub const RESOURCES: &str = "Apps/xpui.spa";
pub const AVAILABLE: bool = cfg!(all(target_os = "linux", target_arch = "x86_64"));
pub const COMPANION: Option<Companion> = Some(Companion {
    link: "https://github.com/Kron4ek/Wine-Builds/releases/download/12.0-rc2/wine-12.0-rc2-amd64-wow64.tar.xz",
    digest: "f4b0b25f0814bbef17e272bca8bb689629540927802cfaef94675b9395233421",
    package: "wine.tar.xz",
    folder: WINE,
    share: 36,
});

const WINE: &str = "wine-12.0-rc2-amd64-wow64";
const BOTTLE: &str = "bottle";
const PERSONAL_DATA: &str = ".local/share";
const PROCESS: &str = "Spotify.exe";
const PREFERENCES: &str = "AppData/Roaming/Spotify/prefs";
const CACHE: &str = "AppData/Local/Spotify";
const ROAMING: &str = "AppData/Roaming/Spotify";
const REPLACED_PARTS: &str = "mscoree,mshtml,winemenubuilder.exe,windows.media.mediacontrol=d";
const LAUNCHER: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/launcher.dll"));
const LAUNCHER_FILE: &str = "drive_c/launcher.dll";
const LAUNCHER_PATH: &str = r"C:\launcher.dll";
const LAUNCHER_KEY: &str =
    r"HKLM\Software\Microsoft\WindowsRuntime\ActivatableClassId\Windows.System.Launcher";
const SCREENS: [&str; 2] = ["DISPLAY", "WAYLAND_DISPLAY"];
const SCREEN_KEY: &str = r"HKCU\Software\Wine\Drivers";
const LIGHT_ARGUMENTS: [&str; 6] = [
    "--no-sandbox",
    "--disable-gpu",
    "--disable-gpu-compositing",
    "--renderer-process-limit=1",
    "--process-per-site",
    "--disk-cache-size=52428800",
];
const HIDDEN_ARGUMENTS: [&str; 3] = [
    "--minimized",
    "--blink-settings=scriptEnabled=false",
    "--disable-software-rasterizer",
];
const FIRST_ARGUMENTS: [&str; 2] = [
    "--in-process-gpu",
    "--enable-features=NetworkServiceInProcess2",
];
const UNITED_ARGUMENT: &str = "--single-process";
const CLOSE_TIMEOUT: Duration = Duration::from_secs(8);
const CLOSE_POLL: Duration = Duration::from_millis(200);

pub struct Engine {
    directory: PathBuf,
    wine: Wine,
    cache: Cache,
    united: AtomicBool,
    fragile: AtomicBool,
}

impl Engine {
    pub fn launch(directory: &Path, cache_limit: u32) -> Result<Self, HostError> {
        if !directory.join(PROCESS).is_file() {
            return Err(HostError::MissingEngine);
        }
        let engine = Self {
            directory: directory.to_owned(),
            wine: Wine::beside(directory),
            cache: Cache::new(cache_limit),
            united: AtomicBool::new(false),
            fragile: AtomicBool::new(false),
        };
        engine.shut_down();
        engine.relaunch(Appearance::Hidden)?;
        Ok(engine)
    }

    pub fn is_running(&self) -> bool {
        !self.processes().is_empty()
    }

    pub fn memory(&self) -> usize {
        self.wine
            .processes()
            .into_iter()
            .chain([std::process::id()])
            .map(proportional_memory)
            .sum()
    }

    pub fn release_unused_memory(&self) {}

    pub fn give_back_claims(&self) {}

    pub fn cache(&self) -> &Cache {
        &self.cache
    }

    pub fn shut_down(&self) {
        if self.is_running() {
            let _ = run(self.wine.command("taskkill").args(["/im", PROCESS]));
            let deadline = Instant::now() + CLOSE_TIMEOUT;
            while self.is_running() && Instant::now() < deadline {
                thread::sleep(CLOSE_POLL);
            }
        } else if self.united.load(Ordering::Relaxed) {
            self.fragile.store(true, Ordering::Relaxed);
        }
        self.united.store(false, Ordering::Relaxed);
        self.wine.stop();
    }

    pub fn relaunch(&self, appearance: Appearance) -> Result<(), HostError> {
        self.cache.tidy();
        self.wine.draw_with(match appearance {
            Appearance::Hidden => "null",
            Appearance::Visible => "x11,wayland",
        })?;
        let mut command = self.wine.command(self.directory.join(PROCESS));
        command.args(LIGHT_ARGUMENTS);
        let united = appearance == Appearance::Hidden && self.can_unite();
        self.united.store(united, Ordering::Relaxed);
        if appearance == Appearance::Hidden {
            command.args(HIDDEN_ARGUMENTS);
            if united {
                command.arg(UNITED_ARGUMENT);
            } else {
                command.args(FIRST_ARGUMENTS);
            }
        }
        let mut child = quiet(&mut command)
            .spawn()
            .map_err(|error| HostError::System("lancement de Spotify", error))?;
        thread::spawn(move || child.wait());
        Ok(())
    }

    fn can_unite(&self) -> bool {
        let settled = preferences().is_some_and(|preferences| preferences.is_file());
        settled && !self.fragile.load(Ordering::Relaxed)
    }

    pub fn processes(&self) -> Vec<u32> {
        self.wine
            .processes()
            .into_iter()
            .filter(|&id| holds(&details(id, "cmdline"), PROCESS.as_bytes()))
            .collect()
    }
}

struct Wine {
    runtime: PathBuf,
    bottle: PathBuf,
}

impl Wine {
    fn beside(engine: &Path) -> Self {
        let root = engine.parent().unwrap_or(engine);
        Self {
            runtime: root.join(WINE).join("bin"),
            bottle: root.join(BOTTLE),
        }
    }

    fn command(&self, program: impl AsRef<Path>) -> Command {
        let mut command = self.tool("wine");
        command.arg(program.as_ref());
        command
    }

    fn fill_bottle(&self) -> Result<(), HostError> {
        let mut command = self.command("wineboot");
        command.arg("-i");
        for screen in SCREENS {
            command.env_remove(screen);
        }
        run(&mut command).map(drop)
    }

    fn tool(&self, name: &str) -> Command {
        let mut command = Command::new(self.runtime.join(name));
        command
            .current_dir("/")
            .env("WINEPREFIX", &self.bottle)
            .env("WINEDLLOVERRIDES", REPLACED_PARTS)
            .env("WINEDEBUG", "-all");
        command
    }

    fn draw_with(&self, driver: &str) -> Result<(), HostError> {
        self.register(SCREEN_KEY, "Graphics", driver)
    }

    fn open_links(&self) -> Result<(), HostError> {
        fs::write(self.bottle.join(LAUNCHER_FILE), LAUNCHER)
            .map_err(|error| HostError::System("Wine", error))?;
        self.register(LAUNCHER_KEY, "DllPath", LAUNCHER_PATH)
    }

    fn register(&self, key: &str, name: &str, value: &str) -> Result<(), HostError> {
        let mut command = self.command("reg");
        command.args(["add", key, "/v", name, "/d", value, "/f"]);
        if run(&mut command)? {
            Ok(())
        } else {
            Err(HostError::MissingEngine)
        }
    }

    fn stop(&self) {
        if self.bottle.is_dir() {
            let _ = run(self.tool("wineserver").arg("-k"));
            let _ = run(self.tool("wineserver").arg("-w"));
        }
    }

    fn processes(&self) -> Vec<u32> {
        let runtime = self.runtime.parent().unwrap_or(&self.runtime);
        fs::read_dir("/proc")
            .into_iter()
            .flatten()
            .flatten()
            .filter(|entry| {
                fs::read_link(entry.path().join("exe"))
                    .is_ok_and(|program| program.starts_with(runtime))
            })
            .filter_map(|entry| entry.file_name().to_str()?.parse().ok())
            .collect()
    }
}

pub fn data_directory() -> Option<PathBuf> {
    let shared = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from);
    let personal = std::env::var_os("HOME").map(|home| PathBuf::from(home).join(PERSONAL_DATA));
    shared
        .filter(|folder| folder.is_absolute())
        .or(personal)
        .or_else(|| Some(std::env::temp_dir()))
}

pub fn cache_directory() -> Option<PathBuf> {
    profile().map(|profile| profile.join(CACHE))
}

pub fn preferences() -> Option<PathBuf> {
    profile().map(|profile| profile.join(PREFERENCES))
}

pub fn client(executable: &Path) -> Command {
    Wine::beside(executable.parent().unwrap_or(executable)).command(executable)
}

pub fn unpack(package: &Path, destination: &Path) -> Result<(), HostError> {
    let wine = Wine::beside(destination);
    wine.fill_bottle()?;
    wine.open_links()?;
    wine.draw_with("null")?;
    let mut target = std::ffi::OsString::from("Z:");
    target.push(destination);
    let unpacked = run(wine.command(package).arg("/extract").arg(target))?;
    wine.stop();
    if unpacked && destination.join(PROCESS).is_file() {
        Ok(())
    } else {
        Err(HostError::MissingEngine)
    }
}

pub fn forget_login() -> Result<(), HostError> {
    preferences().map_or(Ok(()), |preferences| login::forget(&preferences))
}

fn profile() -> Option<PathBuf> {
    let profiles = data_directory()?
        .join(FOLDER)
        .join(BOTTLE)
        .join("drive_c/users");
    fs::read_dir(profiles)
        .ok()?
        .flatten()
        .map(|profile| profile.path())
        .find(|profile| profile.join(ROAMING).is_dir())
}

fn proportional_memory(process: u32) -> usize {
    String::from_utf8_lossy(&details(process, "smaps_rollup"))
        .lines()
        .find_map(|line| {
            line.strip_prefix("Pss:")?
                .split_whitespace()
                .next()?
                .parse()
                .ok()
        })
        .map_or(0, |kibibytes: usize| kibibytes * 1024)
}

fn details(process: u32, kind: &str) -> Vec<u8> {
    fs::read(format!("/proc/{process}/{kind}")).unwrap_or_default()
}

fn holds(text: &[u8], part: &[u8]) -> bool {
    text.windows(part.len()).any(|window| window == part)
}

fn quiet(command: &mut Command) -> &mut Command {
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
}

fn run(command: &mut Command) -> Result<bool, HostError> {
    let outcome: io::Result<_> = quiet(command).status();
    outcome
        .map(|status| status.success())
        .map_err(|error| HostError::System("Wine", error))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wine_stays_beside_the_engine() {
        let wine = Wine::beside(Path::new("/home/a/Rustyfy/engine"));
        assert_eq!(wine.bottle, Path::new("/home/a/Rustyfy/bottle"));
        assert!(wine.runtime.starts_with("/home/a/Rustyfy"));
    }

    #[test]
    fn this_process_weighs_something() {
        assert!(proportional_memory(std::process::id()) > 0);
    }

    #[test]
    fn a_process_is_recognised_by_its_details() {
        assert!(holds(b"C:\\Spotify.exe\0--minimized", PROCESS.as_bytes()));
        assert!(!holds(b"spotify_cli.exe", PROCESS.as_bytes()));
    }
}
