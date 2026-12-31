use std::time::{Duration, Instant};

#[derive(Debug, Default)]
pub struct Clock {
    elapsed: Option<Duration>,
    running_since: Option<Instant>,
}

impl Clock {
    pub fn restart(&mut self, position: Duration, playing: bool, now: Instant) {
        self.elapsed = Some(position);
        self.running_since = playing.then_some(now);
    }

    pub fn set_playing(&mut self, playing: bool, now: Instant) {
        if playing == self.running_since.is_some() {
            return;
        }
        self.elapsed = self.position(now);
        self.running_since = playing.then_some(now);
    }

    pub fn position(&self, now: Instant) -> Option<Duration> {
        let running = self
            .running_since
            .map(|since| now.saturating_duration_since(since))
            .unwrap_or_default();
        self.elapsed.map(|elapsed| elapsed + running)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pauses_do_not_count() {
        let start = Instant::now();
        let second = Duration::from_secs(1);
        let mut clock = Clock::default();
        clock.restart(Duration::ZERO, true, start);
        clock.set_playing(false, start + second * 5);
        clock.set_playing(true, start + second * 60);
        assert_eq!(clock.position(start + second * 62), Some(second * 7));
    }

    #[test]
    fn unknown_position_stays_unknown() {
        let start = Instant::now();
        let mut clock = Clock::default();
        clock.set_playing(true, start);
        assert_eq!(clock.position(start), None);
    }
}
