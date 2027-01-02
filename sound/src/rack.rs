use crate::curve::Recipe;
use crate::filter::Biquad;
use crate::limiter::Limiter;
use crate::number::{narrow, real, whole};

const SECTIONS: usize = 32;
const TURN: f64 = 0.03;
const SILENCE: f64 = 1e-20;

pub type Frame = [f32; 2];

pub struct Rack {
    sections: Vec<Section>,
    level: f64,
    level_wanted: f64,
    left: usize,
    turn: usize,
    limiter: Limiter,
}

#[derive(Clone)]
struct Section {
    now: [f64; 5],
    wanted: [f64; 5],
    busy: bool,
    leaving: bool,
    ears: [Memory; 2],
}

#[derive(Clone, Copy, Default)]
struct Memory {
    heard: [f64; 2],
    said: [f64; 2],
}

impl Rack {
    pub fn new(rate: f64) -> Self {
        let neutral = Section {
            now: parts(&Biquad::NEUTRAL),
            wanted: parts(&Biquad::NEUTRAL),
            busy: false,
            leaving: false,
            ears: [Memory::default(); 2],
        };
        Self {
            sections: vec![neutral; SECTIONS],
            level: 1.0,
            level_wanted: 1.0,
            left: 0,
            turn: whole(rate * TURN).max(1),
            limiter: Limiter::new(rate),
        }
    }

    pub fn tune(&mut self, recipe: &Recipe) {
        let neutral = std::iter::repeat(&Biquad::NEUTRAL);
        for (section, design) in self
            .sections
            .iter_mut()
            .zip(recipe.filters.iter().chain(neutral))
        {
            section.wanted = parts(design);
            section.leaving = *design == Biquad::NEUTRAL;
            section.busy |= !section.leaving;
        }
        self.level_wanted = recipe.level;
        self.left = self.turn;
    }

    pub fn play(&mut self, frames: &mut [Frame]) {
        for frame in frames {
            if self.left > 0 {
                self.turn_knobs();
            }
            for (ear, sample) in frame.iter_mut().enumerate() {
                let filtered = self
                    .sections
                    .iter_mut()
                    .filter(|section| section.busy)
                    .fold(f64::from(*sample), |sound, section| {
                        section.pass(ear, sound)
                    });
                *sample = narrow(filtered * self.level);
            }
            *frame = self.limiter.pass(*frame);
        }
    }

    fn turn_knobs(&mut self) {
        let share = 1.0 / real(self.left);
        self.left -= 1;
        self.level += (self.level_wanted - self.level) * share;
        for section in &mut self.sections {
            for (now, wanted) in section.now.iter_mut().zip(section.wanted) {
                *now += (wanted - *now) * share;
            }
            if self.left == 0 && section.leaving {
                section.busy = false;
                section.ears = [Memory::default(); 2];
            }
        }
    }
}

impl Section {
    fn pass(&mut self, ear: usize, sound: f64) -> f64 {
        let [b0, b1, b2, a1, a2] = self.now;
        let memory = &mut self.ears[ear];
        let [heard, before] = memory.heard;
        let [said, earlier] = memory.said;
        let mut output = b0 * sound + b1 * heard + b2 * before - a1 * said - a2 * earlier;
        if output.abs() < SILENCE {
            output = 0.0;
        }
        memory.heard = [sound, heard];
        memory.said = [output, said];
        output
    }
}

fn parts(design: &Biquad) -> [f64; 5] {
    let [b0, b1, b2] = design.ahead;
    let [a1, a2] = design.back;
    [b0, b1, b2, a1, a2]
}

#[cfg(test)]
mod tests {
    use std::f64::consts::TAU;

    use super::*;
    use crate::number::decibels;
    use crate::{PRESETS, Tuning};

    const RATE: f64 = 48_000.0;

    fn tuned(bands: [f64; 10]) -> Tuning {
        Tuning {
            bands,
            louder: true,
            ..Tuning::default()
        }
    }

    fn tone(frequency: f64, count: usize, loudness: f64) -> Vec<Frame> {
        (0..count)
            .map(|moment| [narrow((TAU * frequency * real(moment) / RATE).sin() * loudness); 2])
            .collect()
    }

    fn strength(frames: &[Frame]) -> f64 {
        let energy: f64 = frames
            .iter()
            .map(|[left, _]| f64::from(*left).powi(2))
            .sum();
        (energy / real(frames.len())).sqrt()
    }

    #[test]
    fn each_slider_moves_its_own_notes() {
        let tuning = tuned([6.0, 0.0, 0.0, -6.0, 0.0, 9.0, 0.0, 0.0, -9.0, 3.0]);
        for (frequency, wanted) in crate::BANDS.iter().zip(tuning.bands) {
            let mut rack = Rack::new(RATE);
            rack.tune(&tuning.recipe(RATE));
            let before = tone(*frequency, 48_000, 0.1);
            let mut after = before.clone();
            rack.play(&mut after);
            let lift = decibels(strength(&after[24_000..]) / strength(&before[24_000..]));
            assert!((lift - wanted).abs() < 0.3, "{frequency} {wanted} {lift}");
        }
    }

    #[test]
    fn moving_the_sliders_makes_no_click() {
        let mut rack = Rack::new(RATE);
        let mut frames = tone(200.0, 96_000, 0.2);
        for (part, block) in frames.chunks_mut(480).enumerate() {
            if part % 7 == 0 {
                let preset = PRESETS[part / 7 % PRESETS.len()];
                rack.tune(&tuned(preset.bands).recipe(RATE));
            }
            rack.play(block);
        }
        let jump = frames
            .windows(2)
            .map(|pair| (pair[1][0] - pair[0][0]).abs())
            .fold(0.0, f32::max);
        assert!(jump < 0.03, "{jump}");
    }

    #[test]
    fn a_flat_setting_gives_the_sound_back_untouched() {
        let mut rack = Rack::new(RATE);
        rack.tune(&Tuning::default().recipe(RATE));
        let before = tone(440.0, 4800, 0.5);
        let mut after = before.clone();
        rack.play(&mut after);
        let late = after.len() - 1000;
        let delay = (0..400).find(|delay| {
            (late..late + 200)
                .all(|place| (after[place][0] - before[place - delay][0]).abs() < 1e-5)
        });
        assert!(delay.is_some());
    }
}
