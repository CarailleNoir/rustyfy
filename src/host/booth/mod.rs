mod output;
#[allow(clippy::inline_always, clippy::ref_as_ptr)]
mod tap;
#[allow(clippy::inline_always, clippy::ref_as_ptr)]
mod voices;

use std::sync::mpsc::{Receiver, RecvTimeoutError, TryRecvError};
use std::time::{Duration, Instant};

use rustyfy_sound::{Frame, Rack, Tuning};
use windows::Win32::System::Threading::AvSetMmThreadCharacteristicsW;
use windows::core::{Result, w};

use self::output::Output;
use self::tap::Tap;
use self::voices::{Voices, WHISPER};
use super::com::Apartment;
use crate::mixer::{Mixer, Order, Report, Scope};

pub const EQUALIZER: bool = true;

const SCAN: Duration = Duration::from_secs(1);
const SLOW_SCAN: Duration = Duration::from_secs(2);
const PATIENCE: Duration = Duration::from_secs(4);
const MOST_FAILURES: u32 = 4;
const LOUD: f32 = WHISPER * 1.6;
const FADE: f32 = 0.002;

pub fn mix(
    processes: impl Fn() -> Vec<u32>,
    orders: &Receiver<Order>,
    mixer: Mixer<'_>,
    report: impl Fn(Report),
) {
    let Ok(apartment) = Apartment::enter() else {
        return;
    };
    let mut task = 0;
    let _ = unsafe { AvSetMmThreadCharacteristicsW(w!("Pro Audio"), &raw mut task) };
    if let Ok(voices) = Voices::open(mixer.orders) {
        let mut booth = Booth {
            processes,
            scope: mixer.scope,
            report,
            voices,
            tuning: None,
            desk: None,
            healed: false,
            failures: 0,
            named: None,
            scanned: Instant::now(),
        };
        booth.serve(orders);
        booth.leave();
    }
    drop(apartment);
}

struct Booth<'a, P, R> {
    processes: P,
    scope: &'a Scope,
    report: R,
    voices: Voices,
    tuning: Option<Box<Tuning>>,
    desk: Option<Desk>,
    healed: bool,
    failures: u32,
    named: Option<String>,
    scanned: Instant,
}

struct Desk {
    tap: Tap,
    output: Output,
    rack: Rack,
    frames: Vec<Frame>,
    fade: f32,
    still: Instant,
}

enum Turn {
    Playing,
    Surprised,
    Still,
}

impl<P: Fn() -> Vec<u32>, R: Fn(Report)> Booth<'_, P, R> {
    fn serve(&mut self, orders: &Receiver<Order>) {
        loop {
            let order = match self.pause() {
                None => match orders.try_recv() {
                    Ok(order) => Some(order),
                    Err(TryRecvError::Empty) => None,
                    Err(TryRecvError::Disconnected) => return,
                },
                Some(pause) if pause.is_zero() => match orders.recv() {
                    Ok(order) => Some(order),
                    Err(_) => return,
                },
                Some(pause) => match orders.recv_timeout(pause) {
                    Ok(order) => Some(order),
                    Err(RecvTimeoutError::Timeout) => None,
                    Err(RecvTimeoutError::Disconnected) => return,
                },
            };
            match order {
                Some(Order::Stop) => return,
                Some(Order::Tune(tuning)) => self.tune(tuning),
                Some(Order::Look) => self.look(),
                None => self.carry_on(),
            }
        }
    }

    fn pause(&self) -> Option<Duration> {
        match &self.desk {
            Some(_) => None,
            _ if self.tuning.is_some() => Some(SCAN),
            _ if self.healed => Some(Duration::ZERO),
            _ => Some(SLOW_SCAN),
        }
    }

    fn tune(&mut self, tuning: Option<Box<Tuning>>) {
        match (&mut self.desk, &tuning) {
            (Some(desk), Some(tuning)) => desk.tune(tuning),
            (Some(_), None) => self.leave(),
            (None, _) => {}
        }
        if tuning.is_none() {
            self.healed = false;
        }
        self.failures = 0;
        self.tuning = tuning;
        self.look();
    }

    fn carry_on(&mut self) {
        let Some(desk) = &mut self.desk else {
            self.look();
            return;
        };
        match desk.turn(self.scope) {
            Ok(Turn::Playing) if self.scanned.elapsed() < SCAN => {}
            Ok(Turn::Playing | Turn::Surprised) => self.look(),
            Ok(Turn::Still) => {
                self.look();
                if !self.voices.any_active() {
                    self.desk = None;
                    self.scope.hush();
                }
            }
            Err(_) => self.fail(),
        }
    }

    fn look(&mut self) {
        self.scanned = Instant::now();
        if self.voices.scan(&(self.processes)()).is_err() {
            return;
        }
        if let Some(name) = self.voices.output_name()
            && self.named.as_ref() != Some(&name)
        {
            (self.report)(Report::Output(name.clone()));
            self.named = Some(name);
        }
        if self.tuning.is_none() {
            self.healed = self.voices.speak_up();
            return;
        }
        if let Some(desk) = &self.desk {
            let elsewhere = self
                .voices
                .active()
                .is_some_and(|voice| !desk.tap.hears(voice) || !desk.output.serves(voice));
            if elsewhere {
                self.desk = None;
            } else {
                self.voices.whisper();
                return;
            }
        }
        if self.voices.any_active() && self.failures < MOST_FAILURES {
            match self.open() {
                Ok(desk) => {
                    self.failures = 0;
                    self.desk = desk;
                    self.voices.whisper();
                }
                Err(_) => self.fail(),
            }
        }
    }

    fn open(&self) -> Result<Option<Desk>> {
        let (Some(voice), Some(tuning)) = (self.voices.leader(), &self.tuning) else {
            return Ok(None);
        };
        let output = Output::open(voice)?;
        let tap = Tap::open(voice.owner(), output.rate())?;
        let mut desk = Desk {
            rack: Rack::new(f64::from(output.rate())),
            tap,
            output,
            frames: Vec::new(),
            fade: 0.0,
            still: Instant::now(),
        };
        desk.tune(tuning);
        desk.tap.start()?;
        Ok(Some(desk))
    }

    fn fail(&mut self) {
        self.leave();
        self.failures += 1;
        if self.failures == MOST_FAILURES {
            (self.report)(Report::Refused);
        }
    }

    fn leave(&mut self) {
        self.healed = self.voices.speak_up();
        self.desk = None;
        self.scope.hush();
    }
}

impl Desk {
    fn tune(&mut self, tuning: &Tuning) {
        self.rack
            .tune(&tuning.recipe(f64::from(self.output.rate())));
    }

    fn turn(&mut self, scope: &Scope) -> Result<Turn> {
        self.tap.wait();
        let mut surprised = false;
        while self.tap.take(&mut self.frames)? {
            let loudest = self
                .frames
                .iter()
                .flatten()
                .fold(0.0_f32, |loudest, sample| loudest.max(sample.abs()));
            if loudest > 0.0 {
                self.still = Instant::now();
            }
            if loudest > LOUD {
                surprised = true;
                self.fade = 0.0;
            }
            for frame in &mut self.frames {
                *frame = frame.map(|sample| sample / WHISPER * self.fade);
                if loudest <= LOUD {
                    self.fade = (self.fade + FADE).min(1.0);
                }
            }
            self.rack.play(&mut self.frames);
            scope.note(&self.frames, f64::from(self.output.rate()));
            self.output.say(&self.frames)?;
        }
        Ok(if surprised {
            Turn::Surprised
        } else if self.still.elapsed() > PATIENCE {
            Turn::Still
        } else {
            Turn::Playing
        })
    }
}
