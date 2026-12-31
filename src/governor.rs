use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

use crate::host::Engine;

const SAMPLE_INTERVAL: Duration = Duration::from_secs(1);
const REPORT_EVERY: u32 = 2;
const RELEASE_INTERVAL: Duration = Duration::from_secs(15);
const URGENT_INTERVAL: Duration = Duration::from_secs(3);
const LONGEST_INTERVAL: Duration = Duration::from_mins(1);
const TARGET_PERCENT: usize = 86;
const URGENT_PERCENT: usize = 94;
const PERCENT_OF_MEBIBYTE: usize = 1024 * 1024 / 100;

pub fn run(engine: &Engine, limit: &AtomicUsize, stopped: &Receiver<()>, report: impl Fn(usize)) {
    let mut last_release: Option<Instant> = None;
    let mut samples = 0_u32;
    let mut patience = URGENT_INTERVAL;
    while stopped.recv_timeout(SAMPLE_INTERVAL) == Err(RecvTimeoutError::Timeout) {
        let used = engine.memory();
        let limit = limit.load(Ordering::Relaxed) * PERCENT_OF_MEBIBYTE;
        let pause = if used > limit * URGENT_PERCENT {
            patience
        } else {
            patience = URGENT_INTERVAL;
            RELEASE_INTERVAL
        };
        let rested = last_release.is_none_or(|instant| instant.elapsed() >= pause);
        if used > limit * TARGET_PERCENT && rested {
            engine.release_unused_memory();
            last_release = Some(Instant::now());
            patience = (patience * 2).min(LONGEST_INTERVAL);
        }
        if samples.is_multiple_of(REPORT_EVERY) {
            report(engine.memory());
        }
        samples = samples.wrapping_add(1);
    }
}
