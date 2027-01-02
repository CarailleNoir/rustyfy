use std::f64::consts::TAU;

use crate::frequency_at;
use crate::number::{decibels, narrow, real, whole};

pub const WINDOW: usize = 4096;
pub const COLUMNS: usize = 96;

const FLOOR: f64 = -72.0;
const TOP: f64 = -6.0;
const TILT: f64 = 3.0;
const RISE: f64 = 0.6;
const FALL: f64 = 0.14;

pub struct Analyser {
    shown: [f64; COLUMNS],
    shape: Vec<f64>,
}

impl Default for Analyser {
    fn default() -> Self {
        Self {
            shown: [0.0; COLUMNS],
            shape: (0..WINDOW)
                .map(|place| 0.5 - 0.5 * (TAU * real(place) / real(WINDOW)).cos())
                .collect(),
        }
    }
}

impl Analyser {
    pub fn look(&mut self, sound: &[f32], rate: f64) -> [f32; COLUMNS] {
        let heights = self.heights(sound, rate);
        for (shown, height) in self.shown.iter_mut().zip(heights) {
            let pace = if height > *shown { RISE } else { FALL };
            *shown += (height - *shown) * pace;
        }
        self.shown.map(narrow)
    }

    pub fn is_still(&self) -> bool {
        self.shown.iter().all(|height| *height < 0.002)
    }

    fn heights(&self, sound: &[f32], rate: f64) -> [f64; COLUMNS] {
        if sound.len() != WINDOW || sound.iter().all(|sample| sample.abs() < 1e-6) {
            return [0.0; COLUMNS];
        }
        let powers = self.powers(sound);
        let bin = |frequency: f64| (frequency * real(WINDOW) / rate).min(real(powers.len() - 1));
        std::array::from_fn(|column| {
            let (start, end) = (
                bin(frequency_at(real(column) / real(COLUMNS))),
                bin(frequency_at(real(column + 1) / real(COLUMNS))),
            );
            let power = if end - start < 1.5 {
                let place = f64::midpoint(start, end);
                let (low, share) = (whole(place), place.fract());
                let next = powers[(low + 1).min(powers.len() - 1)];
                powers[low] * (1.0 - share) + next * share
            } else {
                powers[whole(start)..=whole(end)]
                    .iter()
                    .copied()
                    .fold(0.0, f64::max)
            };
            let octaves = (frequency_at(real(column) / real(COLUMNS)) / 1000.0).log2();
            let level = decibels(power.sqrt()) + TILT * octaves;
            ((level - FLOOR) / (TOP - FLOOR)).clamp(0.0, 1.0)
        })
    }

    fn powers(&self, sound: &[f32]) -> Vec<f64> {
        let mut wave: Vec<(f64, f64)> = sound
            .iter()
            .zip(&self.shape)
            .map(|(&sample, shape)| (f64::from(sample) * shape, 0.0))
            .collect();
        transform(&mut wave);
        let scale = (4.0 / real(WINDOW)).powi(2);
        wave[..WINDOW / 2]
            .iter()
            .map(|(real, imaginary)| (real * real + imaginary * imaginary) * scale)
            .collect()
    }
}

fn transform(wave: &mut [(f64, f64)]) {
    let count = wave.len();
    let shift = usize::BITS - count.trailing_zeros();
    for place in 0..count {
        let mirror = place.reverse_bits() >> shift;
        if mirror > place {
            wave.swap(place, mirror);
        }
    }
    let mut span = 2;
    while span <= count {
        let turns: Vec<(f64, f64)> = (0..span / 2)
            .map(|step| {
                let angle = -TAU * real(step) / real(span);
                (angle.cos(), angle.sin())
            })
            .collect();
        for block in wave.chunks_mut(span) {
            let (near, far) = block.split_at_mut(span / 2);
            for ((near, far), turn) in near.iter_mut().zip(far).zip(&turns) {
                let moved = (
                    far.0 * turn.0 - far.1 * turn.1,
                    far.0 * turn.1 + far.1 * turn.0,
                );
                *far = (near.0 - moved.0, near.1 - moved.1);
                *near = (near.0 + moved.0, near.1 + moved.1);
            }
        }
        span *= 2;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::place_of;

    #[test]
    fn a_note_shows_at_its_place() {
        for note in [110.0, 1000.0, 9000.0] {
            let sound: Vec<f32> = (0..WINDOW)
                .map(|place| narrow((TAU * note * real(place) / 48_000.0).sin() * 0.3))
                .collect();
            let mut analyser = Analyser::default();
            let shown = analyser.look(&sound, 48_000.0);
            let highest = (0..COLUMNS).max_by(|&one, &two| shown[one].total_cmp(&shown[two]));
            let expected = place_of(note) * real(COLUMNS);
            assert!(highest.is_some_and(|column| (real(column) - expected).abs() < 2.0));
            for _ in 0..80 {
                analyser.look(&[0.0; WINDOW], 48_000.0);
            }
            assert!(analyser.is_still());
        }
    }
}
