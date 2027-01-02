use std::collections::BTreeMap;

use rustyfy_sound::{Bands, Correction, Headphone, PRESETS, Tuning, catalogue, read_correction};
use serde::{Deserialize, Serialize};

use crate::github;
use crate::words;

const LARGEST_LIST: u64 = 8 * 1024 * 1024;
const LARGEST_CORRECTION: u64 = 64 * 1024;
const MOST_FOUND: usize = 8;
const TRUSTED: &str = "oratory1990";
const SAME: f64 = 0.05;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Equalizer {
    pub on: bool,
    pub tuning: Tuning,
    pub by_output: bool,
    pub outputs: BTreeMap<String, Tuning>,
    pub own: Vec<OwnPreset>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct OwnPreset {
    pub name: String,
    pub bands: Bands,
}

impl Equalizer {
    pub fn current(&self, output: &str) -> &Tuning {
        self.outputs
            .get(output)
            .filter(|_| self.by_output)
            .unwrap_or(&self.tuning)
    }

    pub fn current_mut(&mut self, output: &str) -> &mut Tuning {
        if self.by_output && !output.is_empty() {
            self.outputs
                .entry(output.to_owned())
                .or_insert_with(|| self.tuning.clone())
        } else {
            &mut self.tuning
        }
    }

    pub fn presets(&self) -> impl Iterator<Item = (&str, &str, &Bands)> {
        let own = self
            .own
            .iter()
            .map(|preset| (preset.name.as_str(), "Ton réglage", &preset.bands));
        PRESETS
            .iter()
            .map(|preset| (preset.name, preset.about, &preset.bands))
            .chain(own)
    }

    pub fn preset_of(&self, bands: &Bands) -> Option<usize> {
        self.presets().position(|(_, _, preset)| {
            preset
                .iter()
                .zip(bands)
                .all(|(one, two)| (one - two).abs() < SAME)
        })
    }

    pub fn keep(&mut self, name: &str, bands: Bands) {
        self.own.retain(|preset| preset.name != name);
        self.own.push(OwnPreset {
            name: name.to_owned(),
            bands,
        });
    }

    pub fn drop_own(&mut self, preset: usize) -> Option<OwnPreset> {
        let place = preset.checked_sub(PRESETS.len())?;
        (place < self.own.len()).then(|| self.own.remove(place))
    }
}

pub fn headphones() -> Option<Vec<Headphone>> {
    let text = fetch(&github::headphones(), LARGEST_LIST)?;
    Some(catalogue(&text)).filter(|list| !list.is_empty())
}

pub fn correction(headphone: &Headphone) -> Option<Correction> {
    let text = fetch(&github::correction(&headphone.path), LARGEST_CORRECTION)?;
    read_correction(&headphone.name, &text)
}

fn fetch(address: &str, limit: u64) -> Option<String> {
    let mut answer = github::agent().get(address).call().ok()?;
    let body = answer.body_mut().with_config().limit(limit);
    body.read_to_string().ok()
}

pub fn find(list: &[Headphone], text: &str) -> Vec<Headphone> {
    let sought = words::fold(text.trim());
    let parts: Vec<&str> = sought.split_whitespace().collect();
    if parts.is_empty() {
        return Vec::new();
    }
    let mut found: Vec<(bool, usize, bool, &Headphone)> = list
        .iter()
        .filter_map(|headphone| {
            let name = words::fold(&headphone.name);
            parts.iter().all(|part| name.contains(part)).then(|| {
                (
                    !name.starts_with(parts[0]),
                    name.chars().count(),
                    headphone.source != TRUSTED,
                    headphone,
                )
            })
        })
        .collect();
    found.sort_by_key(|(inside, length, other, _)| (*inside, *length, *other));
    found
        .into_iter()
        .take(MOST_FOUND)
        .map(|(_, _, _, headphone)| headphone.clone())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn headphone(name: &str, source: &str) -> Headphone {
        Headphone {
            name: name.to_owned(),
            source: source.to_owned(),
            path: String::new(),
        }
    }

    #[test]
    fn the_closest_headphone_comes_first() {
        let list = [
            headphone("Sony WH-1000XM4 (ANC off)", "Rtings"),
            headphone("Sony WH-1000XM4", "crinacle"),
            headphone("Sony WH-1000XM4", TRUSTED),
            headphone("Bose 700", TRUSTED),
        ];
        let found = find(&list, " sony 1000xm4 ");
        assert_eq!(found.len(), 3);
        assert_eq!(found[0].source, TRUSTED);
        assert_eq!(found[2].source, "Rtings");
        assert!(find(&list, "  ").is_empty());
    }

    #[test]
    fn each_output_keeps_its_own_setting() {
        let mut equalizer = Equalizer::default();
        equalizer.current_mut("Casque").bands[0] = 3.0;
        assert_eq!(
            equalizer.current("Enceintes").bands[0].to_bits(),
            3.0_f64.to_bits()
        );
        equalizer.by_output = true;
        equalizer.current_mut("Casque").bands = PRESETS[1].bands;
        assert_eq!(
            equalizer.preset_of(&equalizer.current("Casque").bands),
            Some(1)
        );
        assert_eq!(
            equalizer.preset_of(&equalizer.current("Enceintes").bands),
            None
        );
    }

    #[test]
    fn own_presets_come_after_the_others() {
        let mut equalizer = Equalizer::default();
        let bands = [1.0; 10];
        equalizer.keep("Voiture", [2.0; 10]);
        equalizer.keep("Voiture", bands);
        assert_eq!(equalizer.preset_of(&bands), Some(PRESETS.len()));
        assert_eq!(equalizer.drop_own(0), None);
        assert!(equalizer.drop_own(PRESETS.len()).is_some());
        assert!(equalizer.own.is_empty());
    }
}
