use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, PoisonError};

use rustyfy_sound::{Frame, Tuning, WINDOW};

#[derive(Debug)]
#[cfg_attr(not(windows), allow(dead_code))]
pub enum Order {
    Tune(Option<Box<Tuning>>),
    Look,
    Stop,
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(windows), allow(dead_code))]
pub enum Report {
    Output(String),
    Refused,
}

#[cfg_attr(not(windows), allow(dead_code))]
pub struct Mixer<'a> {
    pub orders: Sender<Order>,
    pub scope: &'a Scope,
}

pub struct Deck {
    pub orders: Sender<Order>,
    pub queue: Receiver<Order>,
    pub scope: Arc<Scope>,
}

impl Default for Deck {
    fn default() -> Self {
        let (orders, queue) = mpsc::channel();
        Self {
            orders,
            queue,
            scope: Arc::default(),
        }
    }
}

pub struct Scope {
    watched: AtomicBool,
    take: Mutex<Take>,
}

struct Take {
    sound: Vec<f32>,
    place: usize,
    rate: f64,
}

impl Default for Scope {
    fn default() -> Self {
        Self {
            watched: AtomicBool::new(false),
            take: Mutex::new(Take {
                sound: vec![0.0; WINDOW],
                place: 0,
                rate: 48_000.0,
            }),
        }
    }
}

impl Scope {
    pub fn watch(&self, watched: bool) {
        self.watched.store(watched, Ordering::Relaxed);
    }

    #[cfg_attr(not(windows), allow(dead_code))]
    pub fn note(&self, frames: &[Frame], rate: f64) {
        if !self.watched.load(Ordering::Relaxed) {
            return;
        }
        if let Ok(mut take) = self.take.try_lock() {
            take.rate = rate;
            for [left, right] in frames {
                let place = take.place;
                take.sound[place] = f32::midpoint(*left, *right);
                take.place = (place + 1) % WINDOW;
            }
        }
    }

    #[cfg_attr(not(windows), allow(dead_code))]
    pub fn hush(&self) {
        self.take
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .sound
            .fill(0.0);
    }

    pub fn read(&self) -> (Vec<f32>, f64) {
        let take = self.take.lock().unwrap_or_else(PoisonError::into_inner);
        let (late, early) = take.sound.split_at(take.place);
        ([early, late].concat(), take.rate)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_latest_sound_comes_last() {
        let scope = Scope::default();
        scope.note(&[[1.0, 1.0]], 44_100.0);
        assert!(scope.read().0.iter().all(|sample| *sample == 0.0));
        scope.watch(true);
        scope.note(&[[0.5, 0.5], [0.2, 0.4]], 44_100.0);
        let (sound, rate) = scope.read();
        assert_eq!(sound.len(), WINDOW);
        assert!((sound[WINDOW - 1] - 0.3).abs() < 1e-6);
        assert!((sound[WINDOW - 2] - 0.5).abs() < 1e-6);
        assert!((rate - 44_100.0).abs() < 1e-6);
    }
}
