use std::time::{Duration, Instant};

use super::{ClientResult, Worker, milliseconds};
use crate::player::{Command, Event, Program};
use crate::spotify::Song;

const START_PATIENCE: Duration = Duration::from_millis(2500);
const ARRIVAL_PATIENCE: Duration = Duration::from_secs(4);
const MOVE_PATIENCE: Duration = Duration::from_secs(12);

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

pub(super) enum Waking {
    Waiting,
    Stuck(Duration),
    Over,
}

impl<N: Fn(Event)> Worker<'_, N> {
    pub(super) fn look_around(&mut self) -> bool {
        self.stage_checked = Instant::now();
        if let Ok(stage) = self.client.stage() {
            self.playback.volume = stage.volume.or(self.playback.volume);
            if stage.outlets != self.outlets {
                self.outlets = stage.outlets;
                self.show_outlets();
            }
        }
        self.is_away()
    }

    pub(super) fn is_away(&self) -> bool {
        self.outlets
            .iter()
            .any(|outlet| outlet.active && !outlet.own)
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
