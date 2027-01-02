use std::collections::VecDeque;

use crate::number::real;
use crate::rack::Frame;

const CEILING: f32 = 0.985;
const AHEAD: f64 = 0.003;
const RELEASE: f64 = 0.12;

pub struct Limiter {
    waiting: VecDeque<Frame>,
    lowest: VecDeque<(usize, f64)>,
    steps: VecDeque<f64>,
    sum: f64,
    held: f64,
    recovery: f64,
    moment: usize,
    span: usize,
}

impl Limiter {
    pub fn new(rate: f64) -> Self {
        let span = crate::number::whole(rate * AHEAD).max(8);
        Self {
            waiting: VecDeque::from(vec![[0.0; 2]; span]),
            lowest: VecDeque::with_capacity(span + 1),
            steps: VecDeque::from(vec![1.0; span]),
            sum: real(span),
            held: 1.0,
            recovery: 1.0 - (-1.0 / (RELEASE * rate)).exp(),
            moment: 0,
            span,
        }
    }

    pub fn pass(&mut self, frame: Frame) -> Frame {
        let peak = frame[0].abs().max(frame[1].abs());
        let needed = if peak > CEILING {
            f64::from(CEILING / peak)
        } else {
            1.0
        };
        let wanted = self.lowest_ahead(needed);
        self.held = wanted.min(self.held + (1.0 - self.held) * self.recovery);
        self.steps.push_back(self.held);
        self.sum += self.held - self.steps.pop_front().unwrap_or(1.0);
        self.waiting.push_back(frame);
        let ready = self.waiting.pop_front().unwrap_or_default();
        let share = crate::number::narrow((self.sum / real(self.span)).min(1.0));
        ready.map(|sample| sample * share)
    }

    fn lowest_ahead(&mut self, needed: f64) -> f64 {
        while self.lowest.back().is_some_and(|(_, kept)| *kept >= needed) {
            self.lowest.pop_back();
        }
        self.lowest.push_back((self.moment, needed));
        while self
            .lowest
            .front()
            .is_some_and(|(moment, _)| moment + self.span < self.moment)
        {
            self.lowest.pop_front();
        }
        self.moment += 1;
        self.lowest.front().map_or(1.0, |(_, kept)| *kept)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::number::narrow;

    #[test]
    fn loud_sounds_stay_under_the_ceiling() {
        let mut limiter = Limiter::new(48_000.0);
        for moment in 0..96_000 {
            let burst = if moment % 9000 < 1500 { 4.0 } else { 0.3 };
            let sample = narrow((real(moment) * 0.13).sin() * burst);
            let [left, right] = limiter.pass([sample, -sample]);
            assert!(left.abs() <= CEILING + 1e-4, "{moment} {left}");
            assert!((left + right).abs() < 1e-6);
        }
    }

    #[test]
    fn quiet_sounds_are_left_alone() {
        let mut limiter = Limiter::new(48_000.0);
        let heard: Vec<f32> = (0..2000)
            .map(|moment| limiter.pass([narrow(real(moment) / 4000.0), 0.0])[0])
            .collect();
        for (moment, sample) in heard.iter().enumerate().skip(limiter.span) {
            let expected = narrow(real(moment - limiter.span) / 4000.0);
            assert!((sample - expected).abs() < 1e-5);
        }
    }
}
