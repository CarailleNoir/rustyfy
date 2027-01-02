use serde::{Deserialize, Serialize};

use crate::filter::{Biquad, Filter};
use crate::headphones::Correction;
use crate::number::{decibels, gain, real};
use crate::{HIGHEST, LOWEST, frequency_at};

pub const BANDS: [f64; 10] = [
    32.0, 64.0, 125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0, 16_000.0,
];
pub const LARGEST_GAIN: f64 = 12.0;

const QUALITY: f64 = 1.15;
const ROUNDS: usize = 24;
const LARGEST_BELL: f64 = 24.0;
const EARS: usize = 96;
const ROOM: f64 = 3.0;
const WEIGHT_RATE: f64 = 48_000.0;
const WEIGHTS: [Biquad; 2] = [
    Biquad {
        ahead: [
            1.535_124_859_586_97,
            -2.691_696_189_406_38,
            1.198_392_810_852_85,
        ],
        back: [-1.690_659_293_182_41, 0.732_480_774_215_85],
    },
    Biquad {
        ahead: [1.0, -2.0, 1.0],
        back: [-1.990_047_454_833_98, 0.990_072_250_366_21],
    },
];

pub type Bands = [f64; BANDS.len()];

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Tuning {
    pub bands: Bands,
    pub correction: Option<Correction>,
    pub louder: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Recipe {
    pub filters: Vec<Biquad>,
    pub level: f64,
}

impl Tuning {
    pub fn filters(&self) -> Vec<Filter> {
        let corrected = self.correction.iter().flat_map(|found| &found.filters);
        corrected.copied().chain(bells(&self.bands)).collect()
    }

    pub fn is_flat(&self) -> bool {
        self.correction.is_none() && self.bands.iter().all(|gain| gain.abs() < 0.05)
    }

    pub fn curve(&self, points: usize) -> Vec<f64> {
        let filters = self.filters();
        places(points)
            .map(|frequency| ideal(&filters, frequency))
            .collect()
    }

    pub fn level(&self) -> f64 {
        let filters = self.filters();
        if self.louder || filters.is_empty() {
            return 0.0;
        }
        let (mut before, mut after, mut highest) = (0.0, 0.0, f64::MIN);
        for frequency in places(EARS) {
            let weight: f64 = WEIGHTS
                .iter()
                .map(|filter| filter.power(frequency, WEIGHT_RATE))
                .product();
            let lift = ideal(&filters, frequency);
            before += weight;
            after += weight * gain(lift).powi(2);
            highest = highest.max(lift);
        }
        let same = -decibels((after / before).sqrt());
        same.min(ROOM - highest)
    }

    pub fn recipe(&self, rate: f64) -> Recipe {
        Recipe {
            filters: self
                .filters()
                .iter()
                .map(|filter| filter.design(rate))
                .filter(|design| *design != Biquad::NEUTRAL)
                .collect(),
            level: gain(self.level()),
        }
    }
}

fn places(points: usize) -> impl Iterator<Item = f64> {
    let last = real(points.max(2) - 1);
    (0..points).map(move |point| frequency_at(real(point) / last).clamp(LOWEST, HIGHEST))
}

fn ideal(filters: &[Filter], frequency: f64) -> f64 {
    filters.iter().map(|filter| filter.ideal(frequency)).sum()
}

fn bells(wanted: &Bands) -> Vec<Filter> {
    let wanted = wanted.map(|gain| gain.clamp(-LARGEST_GAIN, LARGEST_GAIN));
    if wanted.iter().all(|gain| gain.abs() < 1e-3) {
        return Vec::new();
    }
    let mut gains = wanted;
    for _ in 0..ROUNDS {
        let bells = seat(&gains);
        for (place, gain) in gains.iter_mut().enumerate() {
            let missing = wanted[place] - ideal(&bells, BANDS[place]);
            *gain = (*gain + missing).clamp(-LARGEST_BELL, LARGEST_BELL);
        }
    }
    seat(&gains)
}

fn seat(gains: &Bands) -> Vec<Filter> {
    BANDS
        .iter()
        .zip(gains)
        .map(|(&frequency, &gain)| Filter::bell(frequency, gain, QUALITY))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::PRESETS;

    fn tuned(bands: Bands) -> Tuning {
        Tuning {
            bands,
            ..Tuning::default()
        }
    }

    #[test]
    fn the_sound_passes_exactly_where_the_sliders_are() {
        let steep = [12.0, -12.0, 6.0, 0.0, 0.0, 3.0, -4.0, 8.0, 8.0, -6.0];
        for bands in PRESETS
            .iter()
            .map(|preset| preset.bands)
            .chain([[12.0; 10], steep])
        {
            let tuning = tuned(bands);
            let filters = tuning.filters();
            for (frequency, wanted) in BANDS.iter().zip(bands) {
                let heard = ideal(&filters, *frequency);
                assert!(
                    (heard - wanted).abs() < 0.15,
                    "{frequency} {wanted} {heard}"
                );
            }
        }
    }

    #[test]
    fn equal_sliders_make_a_smooth_line() {
        let curve = tuned([6.0; 10]).curve(200);
        let inside = &curve[20..180];
        assert!(inside.iter().all(|gain| (gain - 6.0).abs() < 0.8));
    }

    #[test]
    fn nothing_changes_without_a_setting() {
        let tuning = Tuning::default();
        assert!(tuning.is_flat());
        assert!(tuning.recipe(48_000.0).filters.is_empty());
        assert!((tuning.recipe(48_000.0).level - 1.0).abs() < 1e-9);
    }

    #[test]
    fn the_level_answers_the_curve() {
        assert!((tuned([6.0; 10]).level() + 6.0).abs() < 0.7);
        assert!(tuned([-6.0; 10]).level() > 5.0);
        let bass = tuned([9.0, 9.0, 4.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]);
        assert!(bass.level() <= ROOM - 8.5);
        let louder = Tuning {
            louder: true,
            ..bass
        };
        assert!(louder.level().abs() < 1e-9);
    }
}
