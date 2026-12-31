mod activity;
mod link;

use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

pub use activity::{Headline, Listening, Style};
use link::{Link, Obstacle};
use serde_json::Value;

pub const APPLICATION: &str = "1588250496471146622";

const SPACING: Duration = Duration::from_secs(4);
const RETRY: Duration = Duration::from_secs(15);
const IDLE: Duration = Duration::from_hours(1);

#[derive(Debug)]
pub enum Message {
    Style(Box<Style>),
    Listening(Option<Box<Listening>>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Off,
    Unnamed,
    Refused,
    Searching,
    Connected,
}

pub fn run(messages: &Receiver<Message>, report: impl Fn(State)) {
    let mut presence = Presence::default();
    let mut shown = None;
    loop {
        match messages.recv_timeout(presence.patience()) {
            Ok(message) => {
                presence.learn(message);
                for message in messages.try_iter() {
                    presence.learn(message);
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => {
                presence.leave();
                return;
            }
        }
        let state = presence.advance();
        if shown != Some(state) {
            shown = Some(state);
            report(state);
        }
    }
}

#[derive(Default)]
struct Presence {
    style: Style,
    listening: Option<Box<Listening>>,
    link: Option<(String, Link)>,
    shown: Option<Value>,
    sent: Option<Instant>,
    tried: Option<Instant>,
    pending: bool,
    refused: bool,
}

impl Presence {
    fn learn(&mut self, message: Message) {
        match message {
            Message::Style(style) => {
                self.style = *style;
                self.tried = None;
                self.refused = false;
            }
            Message::Listening(listening) => self.listening = listening,
        }
    }

    fn patience(&self) -> Duration {
        if self.pending {
            let elapsed = self.sent.map(|sent| sent.elapsed()).unwrap_or_default();
            return SPACING.saturating_sub(elapsed);
        }
        let hopeful = self.style.enabled && !self.refused && !self.style.application().is_empty();
        if hopeful && self.link.is_none() {
            RETRY
        } else {
            IDLE
        }
    }

    fn advance(&mut self) -> State {
        self.pending = false;
        if !self.style.enabled {
            self.leave();
            return State::Off;
        }
        let application = self.style.application().to_owned();
        if application.is_empty() {
            self.leave();
            return State::Unnamed;
        }
        if self
            .link
            .as_ref()
            .is_some_and(|(known, _)| *known != application)
        {
            self.leave();
        }
        if self.link.is_none() && self.tried.is_none_or(|tried| tried.elapsed() >= RETRY) {
            self.tried = Some(Instant::now());
            let opened = Link::open(&application);
            self.refused = opened.as_ref().err() == Some(&Obstacle::Refused);
            self.link = opened.ok().map(|link| (application, link));
            self.shown = None;
        }
        if self.refused {
            return State::Refused;
        }
        if self.link.is_none() {
            return State::Searching;
        }
        self.show();
        if self.link.is_some() {
            State::Connected
        } else {
            State::Searching
        }
    }

    fn show(&mut self) {
        let activity = self
            .listening
            .as_ref()
            .and_then(|listening| self.style.activity(listening));
        let wanted = activity.unwrap_or(Value::Null);
        let known = self.shown.as_ref().unwrap_or(&Value::Null);
        if activity::is_same(known, &wanted) {
            return;
        }
        if self.sent.is_some_and(|sent| sent.elapsed() < SPACING) {
            self.pending = true;
            return;
        }
        self.sent = Some(Instant::now());
        let delivered = self
            .link
            .as_mut()
            .is_some_and(|(_, link)| link.show(&wanted).is_ok());
        if delivered {
            self.shown = Some(wanted);
        } else {
            self.link = None;
        }
    }

    fn leave(&mut self) {
        if let Some((_, mut link)) = self.link.take() {
            let _ = link.show(&Value::Null);
        }
        self.shown = None;
    }
}
