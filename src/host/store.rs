use std::fmt;
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, SystemTime};

use sha2::{Digest, Sha256};

use super::{HostError, platform};

pub const RESOURCES: &str = platform::RESOURCES;

pub const FOLDER: &str = "Rustyfy";
const ENGINE: &str = "engine";
const READY: &str = "engine.next";
const UNPACKING: &str = "engine.unpacking";
const OUTDATED: &str = "engine.old";
const EDITION: &str = "engine.edition";
const SETTINGS: &str = "settings.json";
const JOURNAL: &str = "listening.jsonl";
const KEEPSAKE: &str = "last-time.json";
const COVERS: &str = "covers";
const THEMES: &str = "themes";
const WEB: &str = "web";
const BENCH: &str = "atelier";
const WALLPAPER: &str = "wallpaper.jpg";
const PICTURE: &str = "picture.jpg";
const COMPANION_UNPACKING: &str = "companion.unpacking";
const CONNECT_TIMEOUT: Duration = Duration::from_secs(20);
const DOWNLOAD_TIMEOUT: Duration = Duration::from_hours(1);
const REFRESH_INTERVAL: Duration = Duration::from_hours(7 * 24);
const BUFFER: usize = 128 * 1024;

#[cfg_attr(any(windows, target_os = "macos"), allow(dead_code))]
pub struct Companion {
    pub link: &'static str,
    pub digest: &'static str,
    pub package: &'static str,
    pub folder: &'static str,
    pub share: u8,
}

#[derive(Clone)]
pub struct Store {
    root: PathBuf,
}

impl Store {
    pub fn locate() -> Option<Self> {
        let root = platform::data_directory()?.join(FOLDER);
        fs::create_dir_all(&root).ok()?;
        Some(Self { root })
    }

    #[cfg(not(windows))]
    pub fn file(&self, name: &str) -> PathBuf {
        self.root.join(name)
    }

    pub fn settings(&self) -> PathBuf {
        self.root.join(SETTINGS)
    }

    pub fn journal(&self) -> PathBuf {
        self.root.join(JOURNAL)
    }

    pub fn keepsake(&self) -> PathBuf {
        self.root.join(KEEPSAKE)
    }

    pub fn covers(&self) -> PathBuf {
        self.root.join(COVERS)
    }

    pub fn themes(&self) -> PathBuf {
        self.root.join(THEMES)
    }

    pub fn bench(&self) -> PathBuf {
        self.root.join(BENCH)
    }

    pub fn web(&self) -> PathBuf {
        self.root.join(WEB)
    }

    pub fn wallpaper(&self) -> PathBuf {
        self.root.join(WALLPAPER)
    }

    pub fn picture(&self) -> PathBuf {
        self.root.join(PICTURE)
    }

    pub fn engine(&self) -> PathBuf {
        self.root.join(ENGINE)
    }

    pub fn client(&self) -> PathBuf {
        self.engine().join(platform::CLIENT)
    }

    pub fn is_ready(&self) -> bool {
        is_complete(&self.engine())
    }

    pub fn prepare(&self, mut progress: impl FnMut(u8)) -> Result<(), HostError> {
        if !platform::AVAILABLE {
            return Err(HostError::Unsupported);
        }
        let missing = platform::COMPANION.filter(|companion| !self.has(companion));
        let start = missing.as_ref().map_or(0, |companion| companion.share);
        if let Some(companion) = missing {
            self.accompany(&companion, |percent| progress(scaled(percent, 0, start)))?;
        }
        self.adopt();
        if self.is_ready() {
            return Ok(());
        }
        self.fetch(|percent| progress(scaled(percent, start, 100)))?;
        self.adopt();
        if self.is_ready() {
            Ok(())
        } else {
            Err(HostError::MissingEngine)
        }
    }

    pub fn refresh(&self) -> Result<(), HostError> {
        let edition = self.root.join(EDITION);
        let checked = fs::metadata(&edition).and_then(|file| file.modified()).ok();
        let recent = checked
            .and_then(|time| SystemTime::now().duration_since(time).ok())
            .is_some_and(|age| age < REFRESH_INTERVAL);
        if recent {
            return Ok(());
        }
        let known = fs::read_to_string(&edition).unwrap_or_default();
        let latest = latest_edition()?;
        if latest == known {
            return fs::write(&edition, latest).map_err(disk);
        }
        self.fetch(|_| ())
    }

    fn has(&self, companion: &Companion) -> bool {
        self.root.join(companion.folder).is_dir()
    }

    fn accompany(&self, companion: &Companion, progress: impl FnMut(u8)) -> Result<(), HostError> {
        let package = self.root.join(companion.package);
        let unpacking = self.root.join(COMPANION_UNPACKING);
        let _ = fs::remove_dir_all(&unpacking);
        let outcome = download(companion.link, &package, progress).and_then(|_| {
            if digest_of(&package).map_err(disk)? != companion.digest {
                return Err(HostError::Download("fichier abîmé".to_owned()));
            }
            fs::create_dir_all(&unpacking).map_err(disk)?;
            extract(&package, &unpacking)?;
            let (ready, folder) = (
                unpacking.join(companion.folder),
                self.root.join(companion.folder),
            );
            fs::rename(ready, folder).map_err(disk)
        });
        let _ = fs::remove_file(&package);
        let _ = fs::remove_dir_all(&unpacking);
        outcome
    }

    fn adopt(&self) {
        let (ready, engine, outdated) = (
            self.root.join(READY),
            self.engine(),
            self.root.join(OUTDATED),
        );
        let _ = fs::remove_dir_all(&outdated);
        if !is_complete(&ready) {
            return;
        }
        if engine.exists() && fs::rename(&engine, &outdated).is_err() {
            return;
        }
        if fs::rename(&ready, &engine).is_err() {
            let _ = fs::rename(&outdated, &engine);
        }
        let _ = fs::remove_dir_all(&outdated);
    }

    fn fetch(&self, progress: impl FnMut(u8)) -> Result<(), HostError> {
        let package = self.root.join(platform::PACKAGE);
        let (unpacking, ready) = (self.root.join(UNPACKING), self.root.join(READY));
        let _ = fs::remove_dir_all(&unpacking);
        let _ = fs::remove_dir_all(&ready);
        let outcome = download(platform::DOWNLOAD, &package, progress).and_then(|edition| {
            fs::create_dir_all(&unpacking).map_err(disk)?;
            platform::unpack(&package, &unpacking)?;
            fs::rename(&unpacking, &ready).map_err(disk)?;
            fs::write(self.root.join(EDITION), edition).map_err(disk)
        });
        let _ = fs::remove_file(&package);
        let _ = fs::remove_dir_all(&unpacking);
        outcome
    }
}

fn is_complete(engine: &Path) -> bool {
    engine.join(platform::CLIENT).is_file() && engine.join(platform::RESOURCES).is_file()
}

fn scaled(percent: u8, start: u8, end: u8) -> u8 {
    let span = u16::from(end.saturating_sub(start)) * u16::from(percent) / 100;
    start.saturating_add(u8::try_from(span).unwrap_or_default())
}

fn digest_of(file: &Path) -> io::Result<String> {
    let mut seal = Sha256::new();
    io::copy(&mut File::open(file)?, &mut seal)?;
    Ok(format!("{:x}", seal.finalize()))
}

fn extract(package: &Path, destination: &Path) -> Result<(), HostError> {
    let status = Command::new("tar")
        .arg("-xf")
        .arg(package)
        .arg("-C")
        .arg(destination)
        .status()
        .map_err(|error| HostError::System("tar", error))?;
    if status.success() {
        Ok(())
    } else {
        Err(HostError::MissingEngine)
    }
}

fn disk(error: io::Error) -> HostError {
    HostError::System("Écriture sur le disque", error)
}

fn network(error: impl fmt::Display) -> HostError {
    HostError::Download(error.to_string())
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .https_only(true)
        .timeout_connect(Some(CONNECT_TIMEOUT))
        .timeout_recv_response(Some(CONNECT_TIMEOUT))
        .timeout_recv_body(Some(DOWNLOAD_TIMEOUT))
        .build()
        .into()
}

fn edition_of<B>(response: &ureq::http::Response<B>) -> String {
    response
        .headers()
        .get("last-modified")
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default()
        .to_owned()
}

fn latest_edition() -> Result<String, HostError> {
    let response = agent().head(platform::DOWNLOAD).call().map_err(network)?;
    Ok(edition_of(&response))
}

fn download(link: &str, target: &Path, mut progress: impl FnMut(u8)) -> Result<String, HostError> {
    let mut response = agent().get(link).call().map_err(network)?;
    let edition = edition_of(&response);
    let expected = response.body().content_length().unwrap_or_default();
    let mut source = response.body_mut().as_reader();
    let mut file = File::create(target).map_err(disk)?;
    let mut buffer = vec![0; BUFFER];
    let mut received = 0_u64;
    let mut shown = None;
    loop {
        let count = source.read(&mut buffer).map_err(network)?;
        if count == 0 {
            break;
        }
        file.write_all(&buffer[..count]).map_err(disk)?;
        received += count as u64;
        let percent = (received * 100)
            .checked_div(expected)
            .and_then(|percent| u8::try_from(percent.min(100)).ok());
        if percent != shown {
            shown = percent;
            progress(percent.unwrap_or_default());
        }
    }
    if expected > 0 && received != expected {
        return Err(HostError::Download("connexion interrompue".to_owned()));
    }
    file.sync_all().map_err(disk)?;
    Ok(edition)
}

#[cfg(test)]
mod tests {
    use std::env;

    use super::*;

    #[test]
    fn both_downloads_share_one_progress() {
        assert_eq!(
            [0, 50, 100].map(|percent| scaled(percent, 0, 30)),
            [0, 15, 30]
        );
        assert_eq!(
            [0, 50, 100].map(|percent| scaled(percent, 30, 100)),
            [30, 65, 100]
        );
    }

    #[test]
    #[ignore = "télécharge le lecteur officiel complet"]
    fn fetches_a_private_engine() {
        let root = env::temp_dir().join("rustyfy-store-test");
        let _ = fs::remove_dir_all(&root);
        assert!(fs::create_dir_all(&root).is_ok());
        let store = Store { root: root.clone() };
        let mut steps = Vec::new();
        let outcome = store.prepare(|percent| steps.push(percent));
        assert!(outcome.is_ok(), "{outcome:?}");
        assert!(store.is_ready());
        assert_eq!(steps.last(), Some(&100));
        assert!(steps.is_sorted());
        assert!(store.refresh().is_ok());
        assert!(!root.join(READY).exists());
        assert!(!root.join(platform::PACKAGE).exists());
        let _ = fs::remove_dir_all(&root);
    }
}
