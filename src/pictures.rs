use std::fs::File;
use std::io::BufWriter;
use std::path::Path;

use image::codecs::jpeg::JpegEncoder;
use image::imageops::FilterType;
use image::{DynamicImage, ImageReader, Limits};

use crate::covers::Pixels;

const LARGEST_SIDE: u32 = 12_000;
const LARGEST_MEMORY: u64 = 160 * 1024 * 1024;
const WALLPAPER: (u32, u32) = (1920, 1200);
const PLAYLIST: u32 = 640;
const QUALITY: u8 = 86;

pub fn load(source: &Path) -> Option<Pixels> {
    decode(source).map(|picture| pixels(&bounded(picture)))
}

pub fn keep_wallpaper(source: &Path, target: &Path) -> Option<Pixels> {
    let picture = bounded(decode(source)?);
    write(&picture, target)?;
    Some(pixels(&picture))
}

pub fn keep_cover(source: &Path, target: &Path) -> Option<Pixels> {
    let picture = decode(source)?.resize_to_fill(PLAYLIST, PLAYLIST, FilterType::Triangle);
    write(&picture, target)?;
    Some(pixels(&picture))
}

fn bounded(picture: DynamicImage) -> DynamicImage {
    let (width, height) = WALLPAPER;
    if picture.width() > width || picture.height() > height {
        picture.resize_to_fill(width, height, FilterType::Triangle)
    } else {
        picture
    }
}

fn decode(source: &Path) -> Option<DynamicImage> {
    let mut reader = ImageReader::open(source).ok()?.with_guessed_format().ok()?;
    let mut limits = Limits::default();
    limits.max_image_width = Some(LARGEST_SIDE);
    limits.max_image_height = Some(LARGEST_SIDE);
    limits.max_alloc = Some(LARGEST_MEMORY);
    reader.limits(limits);
    reader.decode().ok()
}

fn write(picture: &DynamicImage, target: &Path) -> Option<()> {
    let file = BufWriter::new(File::create(target).ok()?);
    picture
        .to_rgb8()
        .write_with_encoder(JpegEncoder::new_with_quality(file, QUALITY))
        .ok()
}

fn pixels(picture: &DynamicImage) -> Pixels {
    let picture = picture.to_rgba8();
    Pixels::clone_from_slice(picture.as_raw(), picture.width(), picture.height())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn playlist_pictures_become_small_squares() -> Result<(), image::ImageError> {
        let folder = std::env::temp_dir();
        let (source, target) = (
            folder.join("rustyfy-picture-source.png"),
            folder.join("rustyfy-picture-target.jpg"),
        );
        DynamicImage::new_rgb8(1000, 700).save(&source)?;
        let kept = keep_cover(&source, &target);
        assert_eq!(
            kept.map(|kept| (kept.width(), kept.height())),
            Some((640, 640))
        );
        assert!(load(&target).is_some());
        assert!(load(Path::new("nowhere")).is_none());
        std::fs::remove_file(source)?;
        std::fs::remove_file(target)?;
        Ok(())
    }
}
