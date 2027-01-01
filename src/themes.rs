use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::PathBuf;

use rustyfy_theme::{Catalogue, Text, Theme, code};

use crate::github;
use crate::safe;

const LARGEST_CATALOGUE: u64 = 4 * 1024 * 1024;
const NOT_FOUND: u16 = 404;
const OFFICIAL: &[&str] = &include!(concat!(env!("OUT_DIR"), "/official.rs"));

pub struct Wardrobe {
    folder: Option<PathBuf>,
    sources: BTreeMap<String, String>,
    pub official: Vec<Theme>,
    pub community: Vec<Theme>,
    pub mine: Vec<Theme>,
}

impl Wardrobe {
    pub fn open(folder: Option<PathBuf>) -> Self {
        let mut mine: Vec<Theme> = folder
            .as_ref()
            .and_then(|folder| fs::read_dir(folder).ok())
            .into_iter()
            .flatten()
            .filter_map(|entry| {
                let path = entry.ok()?.path();
                path.extension().filter(|kind| *kind == "json")?;
                let theme = Theme::parse(&fs::read_to_string(&path).ok()?).ok()?;
                let expected = path.with_file_name(file_name(&theme));
                if path != expected && !expected.exists() {
                    fs::rename(&path, &expected).ok()?;
                }
                Some(theme)
            })
            .collect();
        mine.sort_by_key(Theme::slug);
        Self {
            folder,
            sources: BTreeMap::new(),
            official: OFFICIAL
                .iter()
                .filter_map(|text| Theme::parse(text).ok())
                .collect(),
            community: Vec::new(),
            mine,
        }
    }

    pub fn welcome(&mut self, catalogue: Catalogue) {
        let told = catalogue.official.iter().chain(&catalogue.community);
        self.sources = told
            .filter_map(|theme| Some((theme.slug(), catalogue.source(theme)?.to_owned())))
            .collect();
        for theme in catalogue.official {
            match self
                .official
                .iter_mut()
                .find(|known| known.slug() == theme.slug())
            {
                Some(known) => *known = theme,
                None => self.official.push(theme),
            }
        }
        self.community = catalogue.community;
    }

    pub fn source(&self, theme: &Theme) -> String {
        let faithful = |text: &&str| Theme::parse(text).is_ok_and(|known| known == *theme);
        let slug = theme.slug();
        let own = self
            .folder
            .as_ref()
            .filter(|_| self.is_mine(&slug))
            .and_then(|folder| fs::read_to_string(folder.join(file_name(theme))).ok());
        if let Some(own) = own.filter(|text| faithful(&text.as_str())) {
            return own;
        }
        self.sources
            .get(&slug)
            .map(String::as_str)
            .into_iter()
            .chain(OFFICIAL.iter().copied())
            .find(faithful)
            .map_or_else(|| code::format(&theme.to_json()), str::to_owned)
    }

    pub fn is_official(&self, theme: &Theme) -> bool {
        self.official
            .iter()
            .any(|known| known.slug() == theme.slug())
    }

    pub fn is_mine(&self, slug: &str) -> bool {
        self.mine.iter().any(|known| known.slug() == slug)
    }

    pub fn free_name(&self, wanted: &str) -> String {
        let named = |number: usize| match number {
            1 => wanted.to_owned(),
            number => format!("{wanted} {number}"),
        };
        (1..=self.mine.len() + self.official.len() + 1)
            .map(named)
            .find(|name| {
                let mut theme = Theme::default();
                theme.name = Text::cleaned(name);
                !self.is_official(&theme) && !self.is_mine(&theme.slug())
            })
            .unwrap_or_else(|| named(1))
    }

    pub fn keep(&mut self, theme: Theme, source: &str) -> io::Result<()> {
        if let Some(folder) = &self.folder {
            fs::create_dir_all(folder)?;
            safe::write(&folder.join(file_name(&theme)), source)?;
        }
        self.mine.retain(|known| known.slug() != theme.slug());
        self.mine.push(theme);
        self.mine.sort_by_key(Theme::slug);
        Ok(())
    }

    pub fn discard(&mut self, index: usize) -> Option<Theme> {
        if index >= self.mine.len() {
            return None;
        }
        let theme = self.mine.remove(index);
        if let Some(folder) = &self.folder {
            let _ = fs::remove_file(folder.join(file_name(&theme)));
        }
        Some(theme)
    }
}

pub fn file_name(theme: &Theme) -> String {
    format!("{}.json", theme.slug())
}

pub fn fetch() -> Option<Catalogue> {
    let mut answer = match github::agent().get(github::catalogue()).call() {
        Err(ureq::Error::StatusCode(NOT_FOUND)) => return Some(Catalogue::default()),
        answer => answer.ok()?,
    };
    let text = answer
        .body_mut()
        .with_config()
        .limit(LARGEST_CATALOGUE)
        .read_to_string()
        .ok()?;
    serde_json::from_str(&text).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_bundled_theme_is_valid() {
        let wardrobe = Wardrobe::open(None);
        assert_eq!(wardrobe.official.len(), OFFICIAL.len());
        assert_eq!(wardrobe.official.first(), Some(&Theme::default()));
        assert!(wardrobe.official.iter().all(|theme| theme.review().is_ok()));
    }

    #[test]
    fn my_themes_are_kept_and_discarded() -> io::Result<()> {
        let folder = std::env::temp_dir().join("rustyfy-themes-test");
        let _ = fs::remove_dir_all(&folder);
        let mut wardrobe = Wardrobe::open(Some(folder.clone()));
        let source = "{ \"name\": \"À moi\" } // mes notes";
        let theme = Theme::parse(source).unwrap_or_default();
        wardrobe.keep(theme.clone(), source)?;
        wardrobe.keep(theme.clone(), source)?;
        let again = Wardrobe::open(Some(folder.clone()));
        assert_eq!(again.mine.len(), 1);
        assert_eq!(again.source(&theme), source);
        wardrobe.discard(0);
        assert!(Wardrobe::open(Some(folder.clone())).mine.is_empty());
        fs::remove_dir_all(&folder)
    }
}
