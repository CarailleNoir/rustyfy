use std::time::{Duration, Instant};

use super::{ClientResult, Worker, milliseconds};
use crate::player::{Command, Event, Program};
use crate::spotify::{Outlet, Song};

const START_PATIENCE: Duration = Duration::from_millis(2500);
const ARRIVAL_PATIENCE: Duration = Duration::from_secs(4);
const MOVE_PATIENCE: Duration = Duration::from_secs(12);
const RETURN_PATIENCE: Duration = Duration::from_secs(4);
const RETURN_WATCH: Duration = Duration::from_secs(12);
const FAINT: f32 = 0.005;
const USUAL_LOUDNESS: f32 = 0.5;

pub(super) struct Move {
    outlet: String,
    since: Instant,
    playing: bool,
}

pub(super) struct Start {
    deadline: Instant,
    position: Duration,
    last: bool,
}

pub(super) struct Loudness {
    level: f32,
    muted: bool,
}

impl Default for Loudness {
    fn default() -> Self {
        Self {
            level: USUAL_LOUDNESS,
            muted: false,
        }
    }
}

pub(super) enum Waking {
    Waiting,
    Stuck(Duration),
    Over,
}

impl<N: Fn(Event)> Worker<'_, N> {
    pub(super) fn look_around(&mut self) -> bool {
        self.stage_checked = Instant::now();
        if let Ok(stage) = self.client.stage() {
            let was_away = self.is_away();
            self.playback.volume = stage.volume.or(self.playback.volume);
            if stage.outlets != self.outlets {
                self.outlets = stage.outlets;
                self.show_outlets();
            }
            if let Some(volume) = self.own_volume() {
                if volume > FAINT && !was_away {
                    self.loudness.level = volume;
                }
                if was_away {
                    self.returned = Some(Instant::now());
                }
            }
        }
        self.is_away()
    }

    pub(super) fn is_away(&self) -> bool {
        self.elsewhere().is_some()
    }

    pub(super) fn elsewhere(&self) -> Option<&Outlet> {
        self.outlets
            .iter()
            .find(|outlet| outlet.active && !outlet.own)
    }

    fn own_volume(&self) -> Option<f32> {
        self.outlets
            .iter()
            .find(|outlet| outlet.active && outlet.own)
            .map(|outlet| outlet.volume)
    }

    pub(super) fn set_volume(&mut self, level: f32) -> ClientResult {
        if let Some(outlet) = self.elsewhere() {
            let (id, name, adjustable) =
                (outlet.id.clone(), outlet.name.clone(), outlet.adjustable);
            if !adjustable {
                self.publish();
                let message = format!("Le volume se règle sur « {name} »");
                (self.notify)(Event::Failure(message));
                return Ok(());
            }
            self.show_volume(level);
            return self.client.set_volume_of(&id, level);
        }
        self.loudness.muted = level <= FAINT;
        if !self.loudness.muted {
            self.loudness.level = level;
        }
        self.show_volume(level);
        self.client.set_volume(level)
    }

    fn is_hushed(&self) -> bool {
        self.own_volume().is_some_and(|volume| volume <= FAINT)
    }

    fn speak_again(&mut self) -> ClientResult {
        let level = self.loudness.level;
        for outlet in self.outlets.iter_mut().filter(|outlet| outlet.own) {
            outlet.volume = level;
        }
        self.show_volume(level);
        self.client.set_volume(level)
    }

    fn show_volume(&mut self, level: f32) {
        self.playback.volume = Some(level);
        self.stage_checked = Instant::now();
        self.publish();
    }

    pub(super) fn check_return(&mut self) -> ClientResult {
        let Some(since) = self.returned else {
            return Ok(());
        };
        let over = since.elapsed() > RETURN_WATCH;
        if over || self.loudness.muted || self.playback.program != Program::Music {
            self.returned = None;
            return Ok(());
        }
        if self.is_hushed() {
            return self.speak_again();
        }
        if !self.playback.playing || self.is_settling() {
            return Ok(());
        }
        let heard = self
            .ear
            .as_ref()
            .is_none_or(|ear| ear.is_sounding(&self.engine.processes()));
        if heard {
            self.returned = None;
            return Ok(());
        }
        self.look_around();
        match self.own_volume() {
            Some(_) if self.is_hushed() => self.speak_again(),
            Some(_) if since.elapsed() > RETURN_PATIENCE => {
                self.returned = None;
                let position = self.clock.position(Instant::now()).unwrap_or_default();
                self.wake(position)
            }
            Some(_) => Ok(()),
            None => {
                self.returned = None;
                Ok(())
            }
        }
    }

    fn show_outlets(&self) {
        (self.notify)(Event::Outlets {
            outlets: self.outlets.clone(),
            awaited: self.moving.as_ref().map(|moving| moving.outlet.clone()),
        });
    }

    pub(super) fn play_on(&mut self, outlet: String) -> ClientResult {
        self.starting = None;
        self.moving = Some(Move {
            outlet: outlet.clone(),
            since: Instant::now(),
            playing: self.playback.playing,
        });
        self.show_outlets();
        self.client.transfer(&outlet).inspect_err(|_| {
            self.moving = None;
            self.show_outlets();
        })
    }

    pub(super) fn follow_move(&mut self) {
        let Some(moving) = &self.moving else {
            return;
        };
        let (wanted, playing) = (moving.outlet.clone(), moving.playing);
        let late = moving.since.elapsed() > MOVE_PATIENCE;
        self.look_around();
        let arrived = self
            .outlets
            .iter()
            .find(|outlet| outlet.active && outlet.id == wanted);
        if let Some(outlet) = arrived {
            if outlet.own {
                self.returned = Some(Instant::now());
            }
            if outlet.own && playing {
                self.starting = Some(self.start_within(ARRIVAL_PATIENCE));
            }
        } else if late {
            (self.notify)(Event::Failure("Cet appareil ne répond pas".to_owned()));
        } else {
            return;
        }
        self.moving = None;
        self.listening = Some(Instant::now());
        self.show_outlets();
        self.publish();
    }

    pub(super) fn expect_start(&mut self) {
        self.starting = Some(self.start_within(START_PATIENCE));
    }

    fn start_within(&self, patience: Duration) -> Start {
        let now = Instant::now();
        Start {
            deadline: now + patience,
            position: self.clock.position(now).unwrap_or_default(),
            last: false,
        }
    }

    pub(super) fn watch_start(&mut self, playing: bool) -> Waking {
        let Some(start) = &self.starting else {
            return Waking::Over;
        };
        if !playing && Instant::now() < start.deadline {
            return Waking::Waiting;
        }
        let waking = if playing || start.last {
            Waking::Over
        } else {
            Waking::Stuck(start.position)
        };
        self.starting = None;
        waking
    }

    pub(super) fn is_settling(&self) -> bool {
        self.starting.is_some() || self.moving.is_some()
    }

    pub(super) fn wake(&mut self, position: Duration) -> ClientResult {
        let silent = self.playback.program != Program::Music || self.playback.uri.is_empty();
        if silent || self.look_around() {
            return Ok(());
        }
        if self.sequence.is_none() {
            self.adopt_queue()?;
        }
        self.heard.clear();
        if self
            .sequence
            .as_ref()
            .is_some_and(|sequence| sequence.current().uri == self.playback.uri)
        {
            self.play_sequence()?;
        } else {
            self.client.play(&self.playback.uri)?;
            self.expect_change();
        }
        self.starting = Some(Start {
            last: true,
            ..self.start_within(ARRIVAL_PATIENCE)
        });
        if position.is_zero() {
            return Ok(());
        }
        self.execute(Command::Seek(milliseconds(position)))
    }

    fn adopt_queue(&mut self) -> ClientResult {
        let playback = &self.playback;
        let current = Song {
            uri: playback.uri.clone(),
            name: playback.title.clone(),
            artists: playback.artists.clone(),
            album: playback.album.clone(),
            cover: playback.cover.clone(),
            saved: playback.saved,
            details: None,
        };
        let context = playback.context.clone();
        let mut songs = vec![current];
        songs.extend(self.client.queue()?);
        self.line_up(songs.into(), 0, false);
        self.context = context;
        Ok(())
    }
}
