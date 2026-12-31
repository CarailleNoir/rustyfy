use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use super::platform;

const MUSIC: &str = "Data";
const PAGES: [&str; 3] = ["Browser/Cache", "Browser/Code Cache", "Browser/GPUCache"];
const LIMIT_KEY: &str = "storage.size=";
const MEBIBYTE: u64 = 1024 * 1024;
const PAGES_LIMIT: u64 = 100 * MEBIBYTE;
const TOLERANCE_PERCENT: u64 = 125;

pub struct Cache {
    limit: AtomicU32,
    emptying: AtomicBool,
}

impl Cache {
    pub fn new(limit: u32) -> Self {
        Self {
            limit: AtomicU32::new(limit),
            emptying: AtomicBool::new(false),
        }
    }

    pub fn limit(&self, mebibytes: u32) {
        self.limit.store(mebibytes, Ordering::Relaxed);
    }

    pub fn empty_next(&self) {
        self.emptying.store(true, Ordering::Relaxed);
    }

    pub fn tidy(&self) {
        let limit = self.limit.load(Ordering::Relaxed);
        if let Some(root) = platform::cache_directory() {
            let emptying = self.emptying.swap(false, Ordering::Relaxed);
            let most = u64::from(limit) * MEBIBYTE * TOLERANCE_PERCENT / 100;
            tidy(&root, most, emptying);
        }
        if let Some(preferences) = platform::preferences() {
            let _ = declare(&preferences, limit);
        }
    }
}

pub fn music() -> Option<PathBuf> {
    let root = platform::cache_directory()?;
    [root.join(MUSIC), root]
        .into_iter()
        .find(|folder| folder.is_dir())
}

pub fn used() -> u64 {
    platform::cache_directory().map_or(0, |root| {
        PAGES
            .iter()
            .chain([&MUSIC])
            .map(|folder| weigh(&root.join(folder)))
            .sum()
    })
}

fn tidy(root: &Path, most: u64, emptying: bool) {
    let music = root.join(MUSIC);
    if emptying || weigh(&music) > most {
        let _ = fs::remove_dir_all(&music);
    }
    let pages = PAGES.map(|folder| root.join(folder));
    if emptying || pages.iter().map(|folder| weigh(folder)).sum::<u64>() > PAGES_LIMIT {
        for folder in pages {
            let _ = fs::remove_dir_all(folder);
        }
    }
}

fn weigh(folder: &Path) -> u64 {
    let mut folders = vec![PathBuf::from(folder)];
    let mut total = 0;
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
            match entry.metadata() {
                Ok(details) if details.is_dir() => folders.push(entry.path()),
                Ok(details) => total += details.len(),
                Err(_) => {}
            }
        }
    }
    total
}

fn declare(preferences: &Path, limit: u32) -> io::Result<()> {
    let text = fs::read_to_string(preferences)?;
    let wanted = with_limit(&text, limit);
    if wanted == text {
        return Ok(());
    }
    fs::write(preferences, wanted)
}

fn with_limit(preferences: &str, limit: u32) -> String {
    let mut kept: String = preferences
        .split_inclusive('\n')
        .filter(|line| !line.starts_with(LIMIT_KEY))
        .collect();
    if !kept.is_empty() && !kept.ends_with('\n') {
        kept.push('\n');
    }
    kept + &format!("{LIMIT_KEY}{limit}\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_limit_replaces_the_former_one_and_nothing_else() {
        let once = with_limit("a.b=1\nstorage.size=9\nautologin.x=\"y\"", 500);
        assert_eq!(once, "a.b=1\nautologin.x=\"y\"\nstorage.size=500\n");
        assert_eq!(with_limit(&once, 500), once);
    }

    #[test]
    fn only_a_full_cache_is_emptied() -> io::Result<()> {
        let root = std::env::temp_dir().join("rustyfy-cache-test");
        let _ = fs::remove_dir_all(&root);
        let song = root.join("Data/00/a.file");
        let login = root.join("Browser/Local Storage/a");
        for file in [&song, &login, &root.join("Browser/Cache/b")] {
            fs::create_dir_all(file.parent().unwrap_or(&root))?;
            fs::write(file, [0; 100])?;
        }
        tidy(&root, 100, false);
        assert!(song.exists());
        tidy(&root, 99, false);
        assert!(!song.exists());
        assert!(root.join("Browser/Cache/b").exists());
        tidy(&root, 100, true);
        assert!(!root.join("Browser/Cache").exists());
        assert!(login.exists());
        fs::remove_dir_all(&root)
    }
}
