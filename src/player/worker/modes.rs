use super::{ClientResult, Upcoming, Worker};
use crate::player::Event;
use crate::spotify::Repeat;

impl<N: Fn(Event)> Worker<'_, N> {
    pub(super) fn toggle_shuffle(&mut self) -> ClientResult {
        let before = self.playback.shuffle;
        let shuffle = !before;
        self.playback.shuffle = shuffle;
        self.publish();
        let outcome = self.client.set_shuffle(shuffle);
        if !self.accept_mode(&outcome) {
            self.playback.shuffle = before;
            self.publish();
            return Ok(());
        }
        self.upcoming = Upcoming::Unknown;
        if let Some(sequence) = &mut self.sequence {
            sequence.shuffle(shuffle);
        }
        self.match_queue()
    }

    pub(super) fn cycle_repeat(&mut self) -> ClientResult {
        let before = self.playback.repeat;
        let repeat = before.cycled();
        self.playback.repeat = repeat;
        self.publish();
        let outcome = self.client.set_repeat(repeat);
        if !self.accept_mode(&outcome) {
            self.playback.repeat = before;
            self.publish();
            return Ok(());
        }
        if let Some(sequence) = &mut self.sequence {
            sequence.set_looping(repeat == Repeat::Context);
        }
        self.match_queue()
    }

    fn accept_mode(&mut self, outcome: &ClientResult) -> bool {
        if outcome.is_ok() {
            return true;
        }
        self.look_around();
        if let Some(outlet) = self.elsewhere() {
            let message = format!("« {} » garde ses propres réglages de lecture", outlet.name);
            (self.notify)(Event::Failure(message));
            return false;
        }
        self.modes_sent = false;
        self.modes_waiting = true;
        true
    }

    pub(super) fn send_modes(&mut self) {
        if !self.modes_sent {
            self.modes_sent = self.client.set_shuffle(self.playback.shuffle).is_ok()
                && self.client.set_repeat(self.playback.repeat).is_ok();
            self.modes_waiting &= !self.modes_sent;
        }
    }

    pub(super) fn send_waiting_modes(&mut self) {
        if self.modes_waiting && self.playback.playing && !self.is_away() {
            self.send_modes();
        }
    }
}
