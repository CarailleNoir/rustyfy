use std::f64::consts::{PI, TAU};

use serde::{Deserialize, Serialize};

use crate::number::{decibels, gain};

const NARROWEST: f64 = 0.1;
const WIDEST: f64 = 12.0;
const HIGHEST_SHARE: f64 = 0.47;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Shape {
    Bell,
    LowShelf,
    HighShelf,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Filter {
    pub shape: Shape,
    pub frequency: f64,
    pub gain: f64,
    pub quality: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Biquad {
    pub ahead: [f64; 3],
    pub back: [f64; 2],
}

impl Biquad {
    pub const NEUTRAL: Self = Self {
        ahead: [1.0, 0.0, 0.0],
        back: [0.0, 0.0],
    };

    fn turned_over(self) -> Self {
        let [first, second, third] = self.ahead;
        let [a1, a2] = self.back;
        Self {
            ahead: [1.0, a1, a2].map(|part| part / first),
            back: [second / first, third / first],
        }
    }

    pub fn power(&self, frequency: f64, rate: f64) -> f64 {
        let wave = Wave::at(TAU * frequency / rate);
        let [b0, b1, b2] = self.ahead;
        let [a1, a2] = self.back;
        wave.power(Shares::of(b0, b1, b2)) / wave.power(Shares::of(1.0, a1, a2)).max(1e-30)
    }
}

#[derive(Clone, Copy)]
struct Shares {
    still: f64,
    fastest: f64,
    middle: f64,
}

impl Shares {
    fn of(first: f64, second: f64, third: f64) -> Self {
        Self {
            still: (first + second + third).powi(2),
            fastest: (first - second + third).powi(2),
            middle: -4.0 * first * third,
        }
    }

    fn filter(self) -> [f64; 3] {
        let (still, fastest) = (self.still.max(0.0).sqrt(), self.fastest.max(0.0).sqrt());
        let even = f64::midpoint(still, fastest);
        let first = f64::midpoint(even, (even * even + self.middle).max(0.0).sqrt());
        let third = -self.middle / (4.0 * first);
        [first, (still - fastest) / 2.0, third]
    }
}

struct Wave {
    still: f64,
    fastest: f64,
    middle: f64,
}

impl Wave {
    fn at(angle: f64) -> Self {
        let fastest = (angle / 2.0).sin().powi(2);
        let still = 1.0 - fastest;
        Self {
            still,
            fastest,
            middle: 4.0 * still * fastest,
        }
    }

    fn power(&self, shares: Shares) -> f64 {
        shares.still * self.still + shares.fastest * self.fastest + shares.middle * self.middle
    }
}

impl Filter {
    pub fn bell(frequency: f64, gain: f64, quality: f64) -> Self {
        Self {
            shape: Shape::Bell,
            frequency,
            gain,
            quality,
        }
    }

    pub fn ideal(&self, frequency: f64) -> f64 {
        decibels(self.analog(frequency).sqrt())
    }

    pub fn design(&self, rate: f64) -> Biquad {
        let centre = self.frequency.min(rate * HIGHEST_SHARE);
        if self.gain.abs() < 1e-4 || !self.is_sound() {
            return Biquad::NEUTRAL;
        }
        let tuned = Self {
            frequency: centre,
            quality: self.quality.clamp(NARROWEST, WIDEST),
            ..*self
        };
        if tuned.shape == Shape::Bell && tuned.gain < 0.0 {
            let lifted = Self {
                gain: -tuned.gain,
                ..tuned
            };
            return lifted.shaped(rate).turned_over();
        }
        tuned.shaped(rate)
    }

    fn shaped(&self, rate: f64) -> Biquad {
        let back = self.poles(rate);
        let bottom = Shares::of(1.0, back[0], back[1]);
        let wave = Wave::at(TAU * self.frequency / rate);
        let lift = self.analog(self.frequency);
        let peak = wave.power(bottom) * lift;
        let still = bottom.still * self.analog(0.0);
        let (fastest, middle) = if self.shape == Shape::Bell {
            let lean = wave.still - wave.fastest;
            let slope = (bottom.fastest - bottom.still + 4.0 * lean * bottom.middle) * lift;
            let middle = (peak - slope * wave.fastest - still) / (4.0 * wave.fastest.powi(2));
            (slope + still - 4.0 * lean * middle, middle)
        } else {
            let fastest = bottom.fastest * self.analog(rate / 2.0);
            let rest = peak - still * wave.still - fastest * wave.fastest;
            (fastest, rest / wave.middle)
        };
        Biquad {
            ahead: Shares {
                still,
                fastest,
                middle,
            }
            .filter(),
            back,
        }
    }

    fn is_sound(&self) -> bool {
        self.frequency > 0.0
            && self.quality > 0.0
            && self.gain.is_finite()
            && self.quality.is_finite()
    }

    fn poles(&self, rate: f64) -> [f64; 2] {
        let (speed, damping) = self.denominator();
        let angle = TAU * self.frequency * speed / rate;
        let decay = (-damping * angle).exp();
        let turn = if damping <= 1.0 {
            ((1.0 - damping * damping).sqrt() * angle).min(PI).cos()
        } else {
            ((damping * damping - 1.0).sqrt() * angle).cosh()
        };
        [-2.0 * decay * turn, decay * decay]
    }

    fn denominator(&self) -> (f64, f64) {
        let root = gain(self.gain / 2.0);
        let width = 1.0 / (2.0 * self.quality);
        match self.shape {
            Shape::Bell => (1.0, width / root),
            Shape::LowShelf => (1.0 / root.sqrt(), width),
            Shape::HighShelf => (root.sqrt(), width),
        }
    }

    fn analog(&self, frequency: f64) -> f64 {
        let root = gain(self.gain / 2.0);
        let speed = frequency / self.frequency;
        let square = speed * speed;
        let pair = |real: f64, imaginary: f64| real * real + imaginary * imaginary;
        let side = root.sqrt() * speed / self.quality;
        match self.shape {
            Shape::Bell => {
                pair(1.0 - square, speed * root / self.quality)
                    / pair(1.0 - square, speed / (root * self.quality))
            }
            Shape::LowShelf => {
                root * root * pair(root - square, side) / pair(1.0 - root * square, side)
            }
            Shape::HighShelf => {
                root * root * pair(1.0 - root * square, side) / pair(root - square, side)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: f64 = 48_000.0;

    fn heard(filter: Filter, frequency: f64) -> f64 {
        decibels(filter.design(RATE).power(frequency, RATE).sqrt())
    }

    #[test]
    fn bells_keep_their_shape_up_to_the_highest_notes() {
        for centre in [32.0, 1000.0, 8000.0, 16_000.0] {
            for gain in [-12.0, -3.0, 6.0, 12.0] {
                let bell = Filter::bell(centre, gain, 1.2);
                assert!((heard(bell, centre) - gain).abs() < 0.01);
                for frequency in [20.0, 200.0, 2000.0, 6000.0, 12_000.0, 18_000.0] {
                    let gap = (heard(bell, frequency) - bell.ideal(frequency)).abs();
                    assert!(gap < 0.45, "{centre} {gain} {frequency} {gap}");
                }
            }
        }
    }

    #[test]
    fn shelves_lift_one_side_only() {
        let low = Filter {
            shape: Shape::LowShelf,
            ..Filter::bell(105.0, 6.0, 0.7)
        };
        let high = Filter {
            shape: Shape::HighShelf,
            ..Filter::bell(10_000.0, -5.0, 0.7)
        };
        assert!((heard(low, 20.0) - 6.0).abs() < 0.2);
        assert!((heard(low, 105.0) - 3.0).abs() < 0.1);
        assert!(heard(low, 5000.0).abs() < 0.1);
        assert!(heard(high, 200.0).abs() < 0.1);
        assert!((heard(high, 10_000.0) + 2.5).abs() < 0.1);
        for frequency in [30.0, 400.0, 7000.0, 15_000.0] {
            assert!((heard(low, frequency) - low.ideal(frequency)).abs() < 0.3);
            assert!((heard(high, frequency) - high.ideal(frequency)).abs() < 0.5);
        }
    }

    #[test]
    fn every_design_is_stable() {
        for shape in [Shape::Bell, Shape::LowShelf, Shape::HighShelf] {
            for frequency in [5.0, 60.0, 3000.0, 20_000.0, 90_000.0] {
                for gain in [-24.0, -1.0, 24.0] {
                    for quality in [0.01, 0.7, 50.0] {
                        let filter = Filter {
                            shape,
                            frequency,
                            gain,
                            quality,
                        };
                        let [a1, a2] = filter.design(RATE).back;
                        assert!(a2.abs() < 1.0 && a1.abs() < 1.0 + a2, "{filter:?}");
                        assert!(
                            filter
                                .design(RATE)
                                .ahead
                                .iter()
                                .all(|part| part.is_finite())
                        );
                    }
                }
            }
        }
        let broken = Filter::bell(0.0, f64::NAN, 1.0);
        assert_eq!(broken.design(RATE), Biquad::NEUTRAL);
    }
}
