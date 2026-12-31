use std::time::{Duration, Instant};

const FIRST_WAIT: Duration = Duration::from_secs(20);
const MOST_ATTEMPTS: u32 = 8;

#[derive(Default)]
pub struct Absence {
    attempts: u32,
    since: Option<Instant>,
}

impl Absence {
    pub fn repeat(&mut self) {
        self.attempts += 1;
        self.since = Some(Instant::now());
    }

    pub const fn is_hopeful(&self) -> bool {
        self.attempts <= MOST_ATTEMPTS
    }

    pub fn is_due(&self) -> bool {
        let wait = FIRST_WAIT * 2_u32.saturating_pow(self.attempts.saturating_sub(1));
        self.since.is_none_or(|since| since.elapsed() >= wait)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_missing_cover_is_forgotten_after_a_while() {
        let mut absence = Absence::default();
        assert!(absence.is_due());
        absence.repeat();
        assert!(!absence.is_due());
        for _ in 0..MOST_ATTEMPTS {
            assert!(absence.is_hopeful());
            absence.repeat();
        }
        assert!(!absence.is_hopeful());
    }
}
