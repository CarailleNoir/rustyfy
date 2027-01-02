use std::fs;
use std::path::PathBuf;

use rustyfy_theme::Theme;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{Map, Value};

use crate::discord::Style;
use crate::equalizer::Equalizer;
use crate::player::{Ban, Moment, Playback};
use crate::safe;

const DEFAULT_VEIL: u8 = 80;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum UpdatePolicy {
    Automatic,
    #[default]
    Ask,
    Never,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub introduced: bool,
    pub beside_store: bool,
    pub lyrics: bool,
    pub skip_silent: bool,
    pub playing_panel: bool,
    pub wide_library: bool,
    pub memory_limit: usize,
    pub cache_limit: u32,
    pub catalogue: bool,
    #[serde(deserialize_with = "tolerant")]
    pub updates: UpdatePolicy,
    pub refresh_engine: bool,
    #[serde(deserialize_with = "tolerant")]
    pub discord: Style,
    #[serde(deserialize_with = "tolerant")]
    pub theme: Theme,
    #[serde(deserialize_with = "tolerant")]
    pub night: Option<Theme>,
    pub pseudonym: String,
    pub wallpaper: bool,
    pub veil: u8,
    #[serde(deserialize_with = "tolerant")]
    pub moment: Option<Moment>,
    #[serde(deserialize_with = "tolerant")]
    pub last: Option<Playback>,
    pub journal: bool,
    pub podcasts: bool,
    #[serde(deserialize_with = "tolerant")]
    pub blocked: Vec<Ban>,
    #[serde(deserialize_with = "tolerant")]
    pub equalizer: Equalizer,
    #[serde(skip)]
    file: Option<PathBuf>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            introduced: false,
            beside_store: false,
            lyrics: true,
            skip_silent: true,
            playing_panel: true,
            wide_library: false,
            memory_limit: 250,
            cache_limit: 1000,
            catalogue: true,
            updates: UpdatePolicy::default(),
            refresh_engine: true,
            discord: Style::default(),
            theme: Theme::default(),
            night: None,
            pseudonym: String::new(),
            wallpaper: false,
            veil: DEFAULT_VEIL,
            moment: None,
            last: None,
            journal: true,
            podcasts: true,
            blocked: Vec::new(),
            equalizer: Equalizer::default(),
            file: None,
        }
    }
}

impl Settings {
    pub fn load(file: Option<PathBuf>) -> Self {
        let text = file.as_ref().and_then(|file| fs::read(file).ok());
        let saved = text.map(|text| {
            serde_json::from_slice::<Self>(&text).unwrap_or_else(|_| {
                if let Some(file) = &file {
                    safe::set_aside(file);
                }
                Self::salvage(&text)
            })
        });
        Self {
            file,
            ..saved.unwrap_or_default()
        }
    }

    fn salvage(text: &[u8]) -> Self {
        let fields: Map<String, Value> = serde_json::from_slice(text).unwrap_or_default();
        let sound = fields
            .into_iter()
            .filter(|(key, value)| {
                let alone = Map::from_iter([(key.clone(), value.clone())]);
                serde_json::from_value::<Self>(alone.into()).is_ok()
            })
            .collect::<Map<_, _>>();
        serde_json::from_value(sound.into()).unwrap_or_default()
    }

    pub fn save(&self) {
        if let Some(file) = &self.file
            && let Ok(text) = serde_json::to_string_pretty(self)
        {
            let _ = safe::write(file, &text);
        }
    }
}

fn tolerant<'de, D, T>(deserializer: D) -> Result<T, D::Error>
where
    D: Deserializer<'de>,
    T: DeserializeOwned + Default,
{
    let value = Value::deserialize(deserializer)?;
    Ok(serde_json::from_value(value).unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn older_files_keep_the_defaults() -> Result<(), serde_json::Error> {
        let settings: Settings = serde_json::from_str(r#"{"lyrics":false,"unknown":1}"#)?;
        assert!(!settings.lyrics);
        assert!(!settings.introduced);
        assert_eq!(settings.memory_limit, 250);
        Ok(())
    }

    #[test]
    fn a_broken_part_does_not_reset_the_rest() -> Result<(), serde_json::Error> {
        let settings: Settings =
            serde_json::from_str(r#"{"lyrics":false,"theme":{"name":"x","evil":1},"updates":7}"#)?;
        assert!(!settings.lyrics);
        assert_eq!(settings.theme, Theme::default());
        assert_eq!(settings.updates, UpdatePolicy::Ask);
        Ok(())
    }

    #[test]
    fn one_bad_field_does_not_lose_the_others() {
        let settings = Settings::salvage(br#"{"lyrics":false,"veil":300,"memory_limit":"x"}"#);
        assert!(!settings.lyrics);
        assert_eq!((settings.veil, settings.memory_limit), (DEFAULT_VEIL, 250));
        assert_eq!(Settings::salvage(b"{\"lyr"), Settings::default());
    }

    #[test]
    fn settings_survive_a_round_trip() -> Result<(), serde_json::Error> {
        let settings = Settings {
            introduced: true,
            updates: UpdatePolicy::Automatic,
            ..Settings::default()
        };
        let text = serde_json::to_string(&settings)?;
        assert_eq!(serde_json::from_str::<Settings>(&text)?, settings);
        Ok(())
    }
}
