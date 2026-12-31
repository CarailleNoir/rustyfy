use std::io::{Cursor, Read};
use std::sync::mpsc::Receiver;
use std::sync::{Mutex, PoisonError};
use std::thread;
use std::time::Duration;

use image::{ImageReader, Limits};
use slint::{Rgba8Pixel, SharedPixelBuffer};

const WORKERS: usize = 4;
const MAX_BYTES: u64 = 4 * 1024 * 1024;
const LARGEST_SIDE: u32 = 4096;
const LARGEST_MEMORY: u64 = 64 * 1024 * 1024;
const TIMEOUT: Duration = Duration::from_secs(10);
const RETRY_DELAY: Duration = Duration::from_secs(1);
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

pub fn run(requests: Receiver<CoverKey>, deliver: impl Fn(CoverKey, Option<Artwork>) + Sync) {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(TIMEOUT))
        .https_only(true)
        .build()
        .into();
    let requests = Mutex::new(requests);
    thread::scope(|scope| {
        for _ in 0..WORKERS {
            scope.spawn(|| {
                while let Some(key) = next(&requests) {
                    let artwork = find(&agent, &key).or_else(|| {
                        thread::sleep(RETRY_DELAY);
                        find(&agent, &key)
                    });
                    deliver(key, artwork);
                }
            });
        }
    });
}

fn find(agent: &ureq::Agent, key: &CoverKey) -> Option<Artwork> {
    let wanted = resized(&key.url, key.size);
    fetch(agent, &wanted, key.size).or_else(|| {
        (wanted != key.url)
            .then(|| fetch(agent, &key.url, key.size))
            .flatten()
    })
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

fn fetch(agent: &ureq::Agent, url: &str, size: CoverSize) -> Option<Artwork> {
    let mut bytes = Vec::new();
    agent
        .get(url)
        .call()
        .ok()?
        .into_body()
        .into_reader()
        .take(MAX_BYTES)
        .read_to_end(&mut bytes)
        .ok()?;
    let edge = size.pixels();
    let mut reader = ImageReader::new(Cursor::new(&bytes))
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
    fn tints_stay_readable_under_white_text() {
        assert_eq!(readable([255, 0, 0]), Tint([150, 0, 0]));
        assert_eq!(dominant(&[]), NEUTRAL);
        let Tint(white) = dominant(&[255; 64]);
        assert_eq!(white, [150; 3]);
    }
}
