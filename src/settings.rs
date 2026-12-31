use std::fs;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub lyrics: bool,
    pub skip_silent: bool,
    pub playing_panel: bool,
    pub wide_library: bool,
    pub memory_limit: usize,
    #[serde(skip)]
    file: Option<PathBuf>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            lyrics: true,
            skip_silent: true,
            playing_panel: true,
            wide_library: false,
            memory_limit: 250,
            file: None,
        }
    }
}

impl Settings {
    pub fn load(file: Option<PathBuf>) -> Self {
        let saved = file
            .as_ref()
            .and_then(|file| fs::read_to_string(file).ok())
            .and_then(|text| serde_json::from_str::<Self>(&text).ok());
        Self {
            file,
            ..saved.unwrap_or_default()
        }
    }

    pub fn save(&self) {
        if let Some(file) = &self.file
            && let Ok(text) = serde_json::to_string_pretty(self)
        {
            let _ = fs::write(file, text);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn older_files_keep_the_defaults() -> Result<(), serde_json::Error> {
        let settings: Settings = serde_json::from_str(r#"{"lyrics":false,"unknown":1}"#)?;
        assert!(!settings.lyrics);
        assert_eq!(settings.memory_limit, 250);
        Ok(())
    }
}
