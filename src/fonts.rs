use std::fs::File;
use std::io::Read;
use std::path::Path;
use std::sync::Arc;

use slint::Global;
use slint::fontique_012::fontique::{Blob, FontInfoOverride, FontWeight};
use slint::fontique_012::shared_collection;

use crate::host::RESOURCES;
use crate::ui::{AppWindow, Theme};

const BODY: &str = "Rustyfy Body";
const TITLE: &str = "Rustyfy Title";

struct Face {
    file: &'static str,
    family: &'static str,
    weight: f32,
}

const FACES: [Face; 4] = [
    Face {
        file: "fonts/SpotifyMixUI-Regular.woff2",
        family: BODY,
        weight: 400.0,
    },
    Face {
        file: "fonts/SpotifyMixUI-Bold.woff2",
        family: BODY,
        weight: 700.0,
    },
    Face {
        file: "fonts/SpotifyMixUITitle-Bold.woff2",
        family: TITLE,
        weight: 700.0,
    },
    Face {
        file: "fonts/SpotifyMixUITitle-Extrabold.woff2",
        family: TITLE,
        weight: 800.0,
    },
];

pub fn dress(window: &AppWindow, engine: &Path) {
    if register(engine).is_some() {
        let theme = Theme::get(window);
        theme.set_spotify_body(BODY.into());
        theme.set_spotify_title(TITLE.into());
    }
}

pub fn names() -> Vec<String> {
    let mut names: Vec<String> = shared_collection()
        .family_names()
        .filter(|name| !name.starts_with(['@', '.']) && ![BODY, TITLE].contains(name))
        .map(str::to_owned)
        .collect();
    names.sort_by_key(|name| name.to_lowercase());
    names.dedup();
    names
}

fn register(engine: &Path) -> Option<()> {
    let mut archive = zip::ZipArchive::new(File::open(engine.join(RESOURCES)).ok()?).ok()?;
    let mut collection = shared_collection();
    for face in FACES {
        let mut compressed = Vec::new();
        archive
            .by_name(face.file)
            .ok()?
            .read_to_end(&mut compressed)
            .ok()?;
        let font = wuff::decompress_woff2(&compressed).ok()?;
        let registered = collection.register_fonts(
            Blob::new(Arc::new(font)),
            Some(FontInfoOverride {
                family_name: Some(face.family),
                weight: Some(FontWeight::new(face.weight)),
                ..FontInfoOverride::default()
            }),
        );
        if registered.is_empty() {
            return None;
        }
    }
    Some(())
}
