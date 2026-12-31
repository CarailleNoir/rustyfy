use std::time::{Duration, Instant};

use slint::{Global, SharedString, Timer, TimerMode};

use super::View;
use crate::player::{Command, Program};
use crate::ui::Session;
use crate::with_view;

const PACE: Duration = Duration::from_secs(5);
const MINUTE: u64 = 60;
const END_OF_SONG: i32 = -1;

#[derive(Default)]
pub struct Sleep {
    rest: Rest,
    timer: Timer,
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Rest {
    #[default]
    Never,
    At(Instant),
    EndOfSong,
}

impl View {
    pub(super) fn sleep_after(&mut self, minutes: i32) {
        self.sleep.rest = match u64::try_from(minutes) {
            Ok(0) => Rest::Never,
            Ok(minutes) => Rest::At(Instant::now() + Duration::from_secs(minutes * MINUTE)),
            Err(_) if minutes == END_OF_SONG => Rest::EndOfSong,
            Err(_) => Rest::Never,
        };
        if matches!(self.sleep.rest, Rest::At(_)) {
            self.sleep.timer.start(TimerMode::Repeated, PACE, || {
                with_view(View::check_sleep);
            });
        } else {
            self.sleep.timer.stop();
        }
        self.show_sleep();
    }

    pub(super) fn sleep_later(&mut self, minutes: i32) {
        if let (Rest::At(moment), Ok(minutes)) = (self.sleep.rest, u64::try_from(minutes)) {
            self.sleep.rest = Rest::At(moment + Duration::from_secs(minutes * MINUTE));
            self.show_sleep();
        }
    }

    pub(super) fn check_sleep(&mut self) {
        let Rest::At(moment) = self.sleep.rest else {
            return;
        };
        if Instant::now() >= moment && self.playback.program == Program::Music {
            self.fall_asleep();
        } else {
            self.show_sleep();
        }
    }

    pub(super) fn sleep_between_songs(&mut self) {
        if self.sleep.rest == Rest::EndOfSong {
            self.sleep_after(0);
            self.sleep.rest = Rest::At(Instant::now());
            self.check_sleep();
        }
    }

    fn fall_asleep(&mut self) {
        self.sleep_after(0);
        self.order(Command::SetPlaying(false));
        self.notify("Minuterie terminée, bonne nuit");
    }

    fn show_sleep(&self) {
        let text = match self.sleep.rest {
            Rest::Never => SharedString::default(),
            Rest::EndOfSong => "Fin du titre".into(),
            Rest::At(moment) => remaining(moment.saturating_duration_since(Instant::now())).into(),
        };
        Session::get(&self.window).set_sleep(text);
    }
}

fn remaining(left: Duration) -> String {
    format!("{} min", left.as_secs().div_ceil(MINUTE).max(1))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_started_minute_is_announced() {
        assert_eq!(remaining(Duration::from_mins(15)), "15 min");
        assert_eq!(remaining(Duration::from_secs(61)), "2 min");
        assert_eq!(remaining(Duration::ZERO), "1 min");
    }
}
