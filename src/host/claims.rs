use std::path::{Path, PathBuf};

use super::{registry, startup};

const PROTOCOL: &str = r"Software\Classes\spotify";
const OPENER: &str = r"Software\Classes\spotify\shell\open\command";
const VALUES: [(&str, &str); 3] = [
    (startup::KEY, "Spotify"),
    (OPENER, ""),
    (r"Software\Classes\spotify\DefaultIcon", ""),
];

pub struct Claims {
    engine: String,
    before: [Option<String>; VALUES.len()],
}

impl Claims {
    pub fn record(engine: &Path) -> Self {
        let engine = engine.display().to_string();
        let installed = installed_client().map(|path| path.display().to_string());
        let before = VALUES.map(|(key, name)| {
            let value = registry::read(key, name)?;
            original(value, &engine, installed.as_deref())
        });
        Self { engine, before }
    }

    pub fn restore(&self) {
        for ((key, name), before) in VALUES.iter().zip(&self.before) {
            let taken = registry::read(key, name).is_some_and(|value| value.contains(&self.engine));
            match before {
                _ if !taken => {}
                Some(value) => registry::write(key, name, value),
                None if *key == OPENER => registry::remove_key(PROTOCOL),
                None => registry::remove(key, name),
            }
        }
    }
}

fn installed_client() -> Option<PathBuf> {
    let roaming = PathBuf::from(std::env::var_os("APPDATA")?);
    Some(roaming.join(r"Spotify\Spotify.exe")).filter(|path| path.is_file())
}

fn original(value: String, engine: &str, installed: Option<&str>) -> Option<String> {
    if value.contains(engine) {
        installed.map(|path| value.replace(engine, path))
    } else {
        Some(value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ENGINE: &str = r"C:\Rustyfy\engine\Spotify.exe";
    const INSTALLED: &str = r"C:\Spotify\Spotify.exe";

    #[test]
    fn foreign_values_are_kept() {
        let value = format!("\"{INSTALLED}\" --autostart");
        assert_eq!(original(value.clone(), ENGINE, None), Some(value));
    }

    #[test]
    fn taken_values_go_back_to_the_installed_client() {
        let value = format!("\"{ENGINE}\" --autostart");
        assert_eq!(
            original(value.clone(), ENGINE, Some(INSTALLED)),
            Some(format!("\"{INSTALLED}\" --autostart"))
        );
        assert_eq!(original(value, ENGINE, None), None);
    }
}
