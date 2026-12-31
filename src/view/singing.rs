use std::cell::RefCell;
use std::rc::Rc;
use std::sync::mpsc::Sender;
use std::time::Duration;

use slint::{Global, ModelRc, Timer, TimerMode, VecModel};

use super::View;
use super::history::Place;
use crate::lyrics::{Lyrics, Request};
use crate::player::{Playback, Program};
use crate::ui::{AppWindow, LyricLine, Lyrics as LyricsView, LyricsState, Session};

const STEP: Duration = Duration::from_millis(100);
const ANTICIPATION: Duration = Duration::from_millis(150);

pub struct Singing {
    pub timer: Timer,
    requests: Sender<Request>,
    uri: String,
    duration_ms: u64,
    starts: Vec<u32>,
    enabled: bool,
}

pub fn start(view: &Rc<RefCell<View>>) {
    let weak = Rc::downgrade(view);
    let singing = &view.borrow().singing;
    singing.timer.start(TimerMode::Repeated, STEP, move || {
        if let Some(view) = weak.upgrade() {
            view.borrow_mut().sing();
        }
    });
    singing.timer.stop();
}

impl Singing {
    pub fn new(requests: Sender<Request>) -> Self {
        Self {
            timer: Timer::default(),
            requests,
            uri: String::new(),
            duration_ms: 0,
            starts: Vec::new(),
            enabled: true,
        }
    }

    pub fn enable(&mut self, enabled: bool) {
        self.enabled = enabled;
        self.uri.clear();
    }

    pub fn listen(&mut self, window: &AppWindow, playback: &Playback) {
        let view = LyricsView::get(window);
        if playback.uri == self.uri && playback.duration_ms == self.duration_ms {
            return;
        }
        view.set_lines(ModelRc::default());
        view.set_active(-1);
        self.starts.clear();
        self.uri.clear();
        if !self.enabled || playback.program == Program::Advertisement || playback.title.is_empty()
        {
            view.set_state(LyricsState::Missing);
            return;
        }
        view.set_state(LyricsState::Loading);
        if playback.uri.is_empty() {
            return;
        }
        self.duration_ms = playback.duration_ms;
        self.uri.clone_from(&playback.uri);
        let _ = self.requests.send(Request {
            uri: playback.uri.clone(),
            title: playback.title.clone(),
            artist: playback.artists.first().cloned().unwrap_or_default(),
            duration_ms: playback.duration_ms,
        });
    }

    pub fn show(&mut self, window: &AppWindow, lyrics: Lyrics) {
        if lyrics.uri != self.uri {
            return;
        }
        if !lyrics.reachable {
            self.uri.clear();
        }
        let view = LyricsView::get(window);
        view.set_active(-1);
        view.set_state(match (lyrics.lines.is_empty(), lyrics.synced) {
            (true, _) => LyricsState::Missing,
            (false, true) => LyricsState::Synced,
            (false, false) => LyricsState::Plain,
        });
        self.starts = if lyrics.synced {
            lyrics.lines.iter().map(|line| line.start_ms).collect()
        } else {
            Vec::new()
        };
        let rows: VecModel<LyricLine> = lyrics
            .lines
            .into_iter()
            .map(|line| LyricLine {
                start: i32::try_from(line.start_ms).unwrap_or_default(),
                text: line.text.into(),
            })
            .collect();
        view.set_lines(ModelRc::from(Rc::new(rows)));
    }

    pub fn follow(&self, window: &AppWindow, position: Option<Duration>) {
        let sung = position.map_or(0, |position| {
            let reached = (position + ANTICIPATION).as_millis();
            self.starts
                .partition_point(|start| u128::from(*start) <= reached)
        });
        let active = i32::try_from(sung).unwrap_or_default() - 1;
        let view = LyricsView::get(window);
        if view.get_active() != active {
            view.set_active(active);
        }
    }
}

impl View {
    pub(super) fn position(&self) -> Option<Duration> {
        self.playback.position_ms.map(|position| {
            let running = if self.playback.playing {
                self.heard_at.elapsed()
            } else {
                Duration::ZERO
            };
            Duration::from_millis(position) + running
        })
    }

    pub(super) fn sing(&mut self) {
        let position = self.position();
        self.singing.follow(&self.window, position);
    }

    pub(super) fn sing_along(&mut self) {
        let shown = Session::get(&self.window).get_immersive();
        if shown || self.history.current() == &Place::Lyrics {
            self.singing.listen(&self.window, &self.playback);
            self.sing();
            if self.playback.playing && !self.singing.starts.is_empty() {
                self.singing.timer.restart();
            } else {
                self.singing.timer.stop();
            }
        } else {
            self.singing.timer.stop();
        }
    }

    pub fn show_lyrics(&mut self, lyrics: Lyrics) {
        self.singing.show(&self.window, lyrics);
        self.sing_along();
    }
}
