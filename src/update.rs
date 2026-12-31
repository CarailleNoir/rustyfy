use std::env;
use std::fmt::{self, Write as _};
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

use serde::Deserialize;
use sha2::{Digest, Sha256};

use crate::github;

pub const WAIT: &str = "--wait";
pub const AVAILABLE: bool = cfg!(windows);

const CURRENT: &str = env!("CARGO_PKG_VERSION");
const ASSET: &str = "rustyfy-windows-x64.exe";
const DIGEST: &str = "sha256:";
const LARGEST: u64 = 200 * 1024 * 1024;
const LARGEST_ANSWER: u64 = 4 * 1024 * 1024;
const BUFFER: usize = 128 * 1024;
const NOT_FOUND: u16 = 404;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Release {
    pub version: String,
    address: String,
    digest: String,
    size: u64,
}

#[derive(Debug)]
pub enum UpdateError {
    Network(String),
    Untrusted,
    Disk(io::Error),
}

#[derive(Deserialize)]
struct Published {
    tag_name: String,
    #[serde(default)]
    assets: Vec<Asset>,
}

#[derive(Deserialize)]
struct Asset {
    name: String,
    browser_download_url: String,
    #[serde(default)]
    digest: Option<String>,
    size: u64,
}

pub fn latest() -> Result<Option<Release>, UpdateError> {
    let answer = github::agent().get(github::latest_release()).call();
    let mut answer = match answer {
        Err(ureq::Error::StatusCode(NOT_FOUND)) => return Ok(None),
        answer => answer.map_err(network)?,
    };
    let text = answer
        .body_mut()
        .with_config()
        .limit(LARGEST_ANSWER)
        .read_to_string()
        .map_err(network)?;
    let published = serde_json::from_str(&text).map_err(network)?;
    newer(published, CURRENT)
}

pub fn install(release: &Release, progress: impl FnMut(u8)) -> Result<(), UpdateError> {
    let current = env::current_exe().map_err(UpdateError::Disk)?;
    let (fresh, former) = (current.with_extension("new"), former(&current));
    let outcome = download(release, &fresh, progress).and_then(|()| {
        let _ = fs::remove_file(&former);
        fs::rename(&current, &former).map_err(UpdateError::Disk)?;
        fs::rename(&fresh, &current).map_err(|error| {
            let _ = fs::rename(&former, &current);
            UpdateError::Disk(error)
        })
    });
    if outcome.is_err() {
        let _ = fs::remove_file(&fresh);
    }
    outcome
}

pub fn sweep() {
    if let Ok(current) = env::current_exe() {
        let _ = fs::remove_file(former(&current));
    }
}

fn former(current: &Path) -> PathBuf {
    current.with_extension("old")
}

fn newer(published: Published, current: &str) -> Result<Option<Release>, UpdateError> {
    let version = published.tag_name.trim_start_matches('v').to_owned();
    if parts(&version) <= parts(current) {
        return Ok(None);
    }
    let Some(asset) = published
        .assets
        .into_iter()
        .find(|asset| asset.name == ASSET)
    else {
        return Ok(None);
    };
    let digest = asset
        .digest
        .as_deref()
        .and_then(|digest| digest.strip_prefix(DIGEST))
        .map(str::to_lowercase);
    let known_place = asset
        .browser_download_url
        .to_lowercase()
        .starts_with(&github::downloads().to_lowercase());
    match digest {
        Some(digest) if known_place && asset.size <= LARGEST => Ok(Some(Release {
            version,
            address: asset.browser_download_url,
            digest,
            size: asset.size,
        })),
        _ => Err(UpdateError::Untrusted),
    }
}

fn parts(version: &str) -> Option<[u32; 3]> {
    let mut numbers = version.split('.').map(|part| part.parse().ok());
    let parts = [numbers.next()??, numbers.next()??, numbers.next()??];
    numbers.next().is_none().then_some(parts)
}

fn download(
    release: &Release,
    target: &Path,
    mut progress: impl FnMut(u8),
) -> Result<(), UpdateError> {
    let mut answer = github::agent()
        .get(&release.address)
        .call()
        .map_err(network)?;
    let mut source = answer.body_mut().as_reader().take(release.size + 1);
    let mut file = File::create(target).map_err(UpdateError::Disk)?;
    let mut seal = Sha256::new();
    let mut buffer = vec![0; BUFFER];
    let mut received = 0_u64;
    loop {
        let count = source.read(&mut buffer).map_err(network)?;
        if count == 0 {
            break;
        }
        seal.update(&buffer[..count]);
        file.write_all(&buffer[..count])
            .map_err(UpdateError::Disk)?;
        received += count as u64;
        let percent = (received * 100).checked_div(release.size);
        progress(
            percent
                .and_then(|percent| u8::try_from(percent.min(100)).ok())
                .unwrap_or_default(),
        );
    }
    file.sync_all().map_err(UpdateError::Disk)?;
    if hexadecimal(&seal.finalize()) == release.digest {
        Ok(())
    } else {
        Err(UpdateError::Untrusted)
    }
}

fn hexadecimal(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut text, byte| {
        let _ = write!(text, "{byte:02x}");
        text
    })
}

fn network(error: impl fmt::Display) -> UpdateError {
    UpdateError::Network(error.to_string())
}

impl fmt::Display for UpdateError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Network(reason) => write!(formatter, "GitHub ne répond pas : {reason}"),
            Self::Untrusted => formatter
                .write_str("Le fichier reçu ne correspond pas à celui publié, il est refusé"),
            Self::Disk(error) => write!(formatter, "Écriture impossible : {error}"),
        }
    }
}

impl std::error::Error for UpdateError {}

#[cfg(test)]
mod tests {
    use super::*;

    fn published(tag: &str, digest: Option<&str>, place: &str) -> Published {
        Published {
            tag_name: tag.to_owned(),
            assets: vec![Asset {
                name: ASSET.to_owned(),
                browser_download_url: format!("{place}{tag}/{ASSET}"),
                digest: digest.map(str::to_owned),
                size: 10,
            }],
        }
    }

    #[test]
    fn only_newer_versions_are_offered() -> Result<(), UpdateError> {
        let offer = |tag| {
            newer(
                published(tag, Some("sha256:AB"), &github::downloads()),
                "0.5.0",
            )
        };
        assert_eq!(
            offer("v0.10.0")?.map(|release| (release.version, release.digest)),
            Some(("0.10.0".to_owned(), "ab".to_owned()))
        );
        assert_eq!(offer("v0.5.0")?, None);
        assert_eq!(offer("v0.4.9")?, None);
        assert_eq!(offer("nightly")?, None);
        Ok(())
    }

    #[test]
    fn files_without_proof_or_from_elsewhere_are_refused() {
        let unsigned = published("v9.0.0", None, &github::downloads());
        let foreign = published("v9.0.0", Some("sha256:ab"), "https://example.com/");
        assert!(matches!(
            newer(unsigned, "0.5.0"),
            Err(UpdateError::Untrusted)
        ));
        assert!(matches!(
            newer(foreign, "0.5.0"),
            Err(UpdateError::Untrusted)
        ));
    }

    #[test]
    fn seals_are_written_in_lowercase_hexadecimal() {
        assert_eq!(
            hexadecimal(&Sha256::digest(b"")),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
    }
}
