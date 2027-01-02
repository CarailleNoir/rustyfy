use std::fs;
use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};
use std::sync::mpsc::Receiver;
use std::sync::{Mutex, PoisonError};
use std::thread;
use std::time::{Duration, SystemTime};

use image::{ImageReader, Limits};
use slint::{Rgba8Pixel, SharedPixelBuffer};

const WORKERS: usize = 4;
const MAX_BYTES: u64 = 4 * 1024 * 1024;
const LARGEST_SIDE: u32 = 4096;
const LARGEST_MEMORY: u64 = 64 * 1024 * 1024;
const TIMEOUT: Duration = Duration::from_secs(10);
const RETRY_DELAY: Duration = Duration::from_secs(1);
const MOST_KEPT: u64 = 40 * 1024 * 1024;
const KEPT_AFTER_TIDYING: u64 = 30 * 1024 * 1024;
const NEUTRAL: Tint = Tint([83, 83, 83]);

pub type Pixels = SharedPixelBuffer<Rgba8Pixel>;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CoverSize {
    Row,
    Card,
    Large,
}

impl CoverSize {
    fn pixels(self) -> u32 {
        match self {
            Self::Row => 64,
            Self::Card => 240,
            Self::Large => 480,
        }
    }

    fn album_variant(self) -> &'static str {
        match self {
            Self::Row => "ab67616d00004851",
            Self::Card => "ab67616d00001e02",
            Self::Large => "ab67616d0000b273",
        }
    }

    fn artist_variant(self) -> &'static str {
        match self {
            Self::Row => "ab6761610000f178",
            Self::Card => "ab67616100005174",
            Self::Large => "ab6761610000e5eb",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct CoverKey {
    pub url: String,
    pub size: CoverSize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tint(pub [u8; 3]);

pub struct Artwork {
    pub pixels: Pixels,
    pub tint: Tint,
}

impl Artwork {
    pub fn of(pixels: Pixels) -> Self {
        Self {
            tint: dominant(pixels.as_bytes()),
            pixels,
        }
    }
}

struct Painter {
    agent: ureq::Agent,
    folder: Option<PathBuf>,
}

pub fn run(
    folder: Option<PathBuf>,
    requests: Receiver<CoverKey>,
    deliver: impl Fn(CoverKey, Option<Artwork>) + Sync,
) {
    let painter = Painter {
        agent: ureq::Agent::config_builder()
            .timeout_global(Some(TIMEOUT))
            .https_only(true)
            .build()
            .into(),
        folder,
    };
    let requests = Mutex::new(requests);
    thread::scope(|scope| {
        for _ in 0..WORKERS {
            scope.spawn(|| {
                while let Some(key) = next(&requests) {
                    let artwork = painter.find(&key).or_else(|| {
                        thread::sleep(RETRY_DELAY);
                        painter.find(&key)
                    });
                    deliver(key, artwork);
                }
            });
        }
        scope.spawn(|| {
            if let Some(folder) = &painter.folder {
                tidy(folder, MOST_KEPT, KEPT_AFTER_TIDYING);
            }
        });
    });
}

impl Painter {
    fn find(&self, key: &CoverKey) -> Option<Artwork> {
        let wanted = resized(&key.url, key.size);
        self.fetch(&wanted, key.size).or_else(|| {
            (wanted != key.url)
                .then(|| self.fetch(&key.url, key.size))
                .flatten()
        })
    }

    fn fetch(&self, url: &str, size: CoverSize) -> Option<Artwork> {
        let kept = self.folder.as_ref().map(|folder| folder.join(name_of(url)));
        if let Some(artwork) = kept
            .as_ref()
            .and_then(|file| fs::read(file).ok())
            .and_then(|bytes| decode(&bytes, size))
        {
            return Some(artwork);
        }
        let bytes = self.download(url)?;
        let artwork = decode(&bytes, size)?;
        if let Some(file) = &kept {
            keep(file, &bytes);
        }
        Some(artwork)
    }

    fn download(&self, url: &str) -> Option<Vec<u8>> {
        let mut bytes = Vec::new();
        self.agent
            .get(url)
            .call()
            .ok()?
            .into_body()
            .into_reader()
            .take(MAX_BYTES)
            .read_to_end(&mut bytes)
            .ok()?;
        Some(bytes)
    }
}

fn keep(file: &Path, bytes: &[u8]) {
    let draft = file.with_extension("part");
    let written = fs::write(&draft, bytes).or_else(|_| {
        fs::create_dir_all(file.parent().unwrap_or(file))?;
        fs::write(&draft, bytes)
    });
    if written.is_ok() {
        let _ = fs::rename(&draft, file);
    }
}

fn name_of(url: &str) -> String {
    let hash = url.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
    });
    format!("{hash:016x}")
}

fn tidy(folder: &Path, most: u64, wanted: u64) {
    let Ok(files) = fs::read_dir(folder) else {
        return;
    };
    let mut files: Vec<(SystemTime, u64, PathBuf)> = files
        .flatten()
        .filter_map(|file| {
            let about = file.metadata().ok().filter(fs::Metadata::is_file)?;
            Some((about.modified().ok()?, about.len(), file.path()))
        })
        .collect();
    let mut total: u64 = files.iter().map(|(_, size, _)| size).sum();
    if total <= most {
        return;
    }
    files.sort_unstable();
    for (_, size, path) in files {
        if total <= wanted {
            return;
        }
        if fs::remove_file(path).is_ok() {
            total -= size;
        }
    }
}

fn next(requests: &Mutex<Receiver<CoverKey>>) -> Option<CoverKey> {
    requests
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .recv()
        .ok()
}

fn resized(url: &str, size: CoverSize) -> String {
    let replace = |known: [&str; 3], wanted: &str| {
        known
            .into_iter()
            .find(|variant| url.contains(variant))
            .map(|variant| url.replace(variant, wanted))
    };
    let sizes = [CoverSize::Row, CoverSize::Card, CoverSize::Large];
    replace(sizes.map(CoverSize::album_variant), size.album_variant())
        .or_else(|| replace(sizes.map(CoverSize::artist_variant), size.artist_variant()))
        .unwrap_or_else(|| url.to_owned())
}

fn decode(bytes: &[u8], size: CoverSize) -> Option<Artwork> {
    let edge = size.pixels();
    let mut reader = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .ok()?;
    let mut limits = Limits::default();
    limits.max_image_width = Some(LARGEST_SIDE);
    limits.max_image_height = Some(LARGEST_SIDE);
    limits.max_alloc = Some(LARGEST_MEMORY);
    reader.limits(limits);
    let decoded = reader.decode().ok()?;
    let fitted = if decoded.width() > edge || decoded.height() > edge {
        decoded.thumbnail(edge, edge).into_rgba8()
    } else {
        decoded.into_rgba8()
    };
    Some(Artwork::of(Pixels::clone_from_slice(
        fitted.as_raw(),
        fitted.width(),
        fitted.height(),
    )))
}

fn dominant(pixels: &[u8]) -> Tint {
    let mut weighted = [0_u64; 3];
    let mut total = 0_u64;
    for pixel in pixels.as_chunks::<4>().0.iter().step_by(7) {
        let [red, green, blue, _] = pixel.map(u64::from);
        let highest = red.max(green).max(blue);
        let lowest = red.min(green).min(blue);
        let weight = (highest - lowest).pow(2) / 16 + 1;
        for (sum, channel) in weighted.iter_mut().zip([red, green, blue]) {
            *sum += channel * weight;
        }
        total += weight;
    }
    if total == 0 {
        return NEUTRAL;
    }
    readable(weighted.map(|sum| sum / total))
}

fn readable(channels: [u64; 3]) -> Tint {
    const BRIGHTEST: u64 = 150;
    const DARKEST: u64 = 70;
    let highest = channels.into_iter().max().unwrap_or_default().max(1);
    let wanted = highest.clamp(DARKEST, BRIGHTEST);
    Tint(channels.map(|channel| u8::try_from(channel * wanted / highest).unwrap_or(u8::MAX)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_covers_change_size() {
        assert_eq!(
            resized("x/ab67616d00004851ff", CoverSize::Large),
            "x/ab67616d0000b273ff"
        );
        assert_eq!(
            resized("x/ab6761610000f178ff", CoverSize::Card),
            "x/ab67616100005174ff"
        );
        assert_eq!(resized("https://other", CoverSize::Row), "https://other");
    }

    #[test]
    fn the_oldest_covers_make_room() -> std::io::Result<()> {
        let folder = std::env::temp_dir().join(format!("rustyfy-covers-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        for (age, name) in (0..4_u64).zip(["a", "b", "c", "d"]) {
            let file = folder.join(name_of(name));
            keep(&file, &[0; 100]);
            let time = SystemTime::now() - Duration::from_secs(100 - age * 10);
            fs::File::options()
                .write(true)
                .open(&file)?
                .set_modified(time)?;
        }
        tidy(&folder, 400, 200);
        assert_eq!(fs::read_dir(&folder)?.count(), 4);
        tidy(&folder, 300, 200);
        let left = ["a", "b", "c", "d"].map(|name| folder.join(name_of(name)).exists());
        assert_eq!(left, [false, false, true, true]);
        fs::remove_dir_all(folder)
    }

    #[test]
    fn tints_stay_readable_under_white_text() {
        assert_eq!(readable([255, 0, 0]), Tint([150, 0, 0]));
        assert_eq!(dominant(&[]), NEUTRAL);
        let Tint(white) = dominant(&[255; 64]);
        assert_eq!(white, [150; 3]);
    }
}
