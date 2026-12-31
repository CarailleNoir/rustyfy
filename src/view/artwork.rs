use std::collections::HashMap;
use std::sync::mpsc::Sender;

use slint::Image;

use crate::covers::{Artwork, CoverKey, CoverSize, Tint};

const SMALL_BYTES: usize = 9 * 1024 * 1024;
const LARGE_BYTES: usize = 7 * 1024 * 1024;
const PIXEL_BYTES: usize = 4;

pub struct Gallery {
    requests: Sender<CoverKey>,
    known: HashMap<CoverKey, Slot>,
    chosen: HashMap<String, Piece>,
    moment: u64,
}

enum Slot {
    Awaited,
    Hung {
        piece: Piece,
        bytes: usize,
        last_use: u64,
    },
}

#[derive(Clone)]
pub struct Piece {
    pub image: Image,
    pub tint: Tint,
}

impl Gallery {
    pub fn new(requests: Sender<CoverKey>) -> Self {
        Self {
            requests,
            known: HashMap::new(),
            chosen: HashMap::new(),
            moment: 0,
        }
    }

    pub fn piece(&mut self, url: Option<&str>, size: CoverSize) -> Option<Piece> {
        let url = url?;
        if let Some(piece) = self.chosen.get(url) {
            return Some(piece.clone());
        }
        let key = CoverKey {
            url: url.to_owned(),
            size,
        };
        self.moment += 1;
        match self.known.get_mut(&key) {
            Some(Slot::Hung {
                piece, last_use, ..
            }) => {
                *last_use = self.moment;
                Some(piece.clone())
            }
            Some(Slot::Awaited) => None,
            None => {
                let _ = self.requests.send(key.clone());
                self.known.insert(key, Slot::Awaited);
                None
            }
        }
    }

    pub fn largest(&mut self, url: Option<&str>) -> Option<Piece> {
        self.piece(url, CoverSize::Large).or_else(|| {
            [CoverSize::Card, CoverSize::Row]
                .into_iter()
                .find_map(|size| {
                    let key = CoverKey {
                        url: url?.to_owned(),
                        size,
                    };
                    match self.known.get(&key) {
                        Some(Slot::Hung { piece, .. }) => Some(piece.clone()),
                        _ => None,
                    }
                })
        })
    }

    pub fn image(&mut self, url: Option<&str>, size: CoverSize) -> Image {
        self.piece(url, size)
            .map(|piece| piece.image)
            .unwrap_or_default()
    }

    pub fn store(&mut self, key: CoverKey, artwork: Artwork) -> Piece {
        let large = key.size == CoverSize::Large;
        let bytes = artwork.pixels.as_slice().len() * PIXEL_BYTES;
        let piece = Piece {
            image: Image::from_rgba8(artwork.pixels),
            tint: artwork.tint,
        };
        self.moment += 1;
        self.known.insert(
            key,
            Slot::Hung {
                piece: piece.clone(),
                bytes,
                last_use: self.moment,
            },
        );
        self.make_room(large);
        piece
    }

    pub fn choose(&mut self, owner: &str, artwork: Artwork) -> String {
        let prefix = format!("{owner}#");
        self.chosen.retain(|url, _| !url.starts_with(&prefix));
        self.moment += 1;
        let url = format!("{prefix}{}", self.moment);
        let piece = Piece {
            image: Image::from_rgba8(artwork.pixels),
            tint: artwork.tint,
        };
        self.chosen.insert(url.clone(), piece);
        url
    }

    pub fn forget(&mut self, key: &CoverKey) {
        self.known.remove(key);
    }

    fn make_room(&mut self, large: bool) {
        let capacity = if large { LARGE_BYTES } else { SMALL_BYTES };
        let mut hung: Vec<(u64, usize)> = self
            .known
            .iter()
            .filter(|(key, _)| (key.size == CoverSize::Large) == large)
            .filter_map(|(_, slot)| match slot {
                Slot::Hung {
                    bytes, last_use, ..
                } => Some((*last_use, *bytes)),
                Slot::Awaited => None,
            })
            .collect();
        if hung.iter().map(|(_, bytes)| bytes).sum::<usize>() <= capacity {
            return;
        }
        hung.sort_unstable_by(|left, right| right.cmp(left));
        let mut kept = 0;
        let oldest = hung
            .iter()
            .take_while(|(_, bytes)| {
                kept += bytes;
                kept <= capacity / 4 * 3
            })
            .last()
            .map_or(0, |(last_use, _)| *last_use);
        self.known.retain(|key, slot| match slot {
            Slot::Hung { last_use, .. } if (key.size == CoverSize::Large) == large => {
                *last_use >= oldest
            }
            _ => true,
        });
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;

    use super::*;
    use crate::covers::Pixels;

    fn key(number: usize) -> CoverKey {
        CoverKey {
            url: number.to_string(),
            size: CoverSize::Card,
        }
    }

    #[test]
    fn a_chosen_cover_replaces_the_previous_one() {
        let (requests, asked) = mpsc::channel();
        let mut gallery = Gallery::new(requests);
        let mut choose = || {
            let artwork = Artwork::of(Pixels::new(8, 8));
            gallery.choose("spotify:playlist:a", artwork)
        };
        let (first, second) = (choose(), choose());
        assert_ne!(first, second);
        assert!(gallery.piece(Some(&second), CoverSize::Row).is_some());
        assert_eq!(asked.try_iter().count(), 0);
        assert!(gallery.piece(Some(&first), CoverSize::Row).is_none());
    }

    #[test]
    fn the_least_used_covers_leave_first() {
        let (requests, asked) = mpsc::channel();
        let mut gallery = Gallery::new(requests);
        for number in 0..60 {
            let artwork = Artwork {
                pixels: Pixels::new(240, 240),
                tint: Tint([0; 3]),
            };
            gallery.store(key(number), artwork);
            assert!(gallery.piece(Some("0"), CoverSize::Card).is_some());
        }
        assert!(gallery.piece(Some("59"), CoverSize::Card).is_some());
        assert!(gallery.piece(Some("1"), CoverSize::Card).is_none());
        assert_eq!(asked.try_iter().count(), 1);
    }
}
