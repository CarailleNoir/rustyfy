mod modes;
mod outlets;

use std::collections::{HashMap, HashSet, VecDeque};
use std::mem::{discriminant, replace};
use std::slice;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc;
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::thread;
use std::time::{Duration, Instant};

use self::outlets::{Loudness, Move, Start, Waking};
use super::clock::Clock;
use super::sequence::{Sequence, Step, is_heard};
use super::{Bans, Command, Context, Event, Moment, Playback, Program};
use crate::governor;
use crate::host::{self, Appearance, Ear, Engine, HostError, Store};
use crate::mixer::{Deck, Mixer, Order};
use crate::spotify::{Client, ClientError, Current, Outlet, Repeat, Song, join};

const DEFAULT_MEMORY: usize = 250;
const DEFAULT_CACHE: u32 = 1000;
const UPDATE_DELAY: Duration = Duration::from_mins(2);
const START_TIMEOUT: Duration = Duration::from_secs(20);
const START_POLL: Duration = Duration::from_millis(150);
const LOGIN_POLL: Duration = Duration::from_secs(2);
const RELAUNCH_INTERVAL: Duration = Duration::from_secs(15);
const PLAYING_POLL: Duration = Duration::from_secs(2);
const PAUSED_POLL: Duration = Duration::from_secs(5);
const IDLE_POLL: Duration = Duration::from_secs(20);
const IDLE_AFTER: Duration = Duration::from_mins(3);
const AWAITING_POLL: Duration = Duration::from_millis(250);
const CHANGE_TIMEOUT: Duration = Duration::from_secs(4);
const TRACK_END_MARGIN: Duration = Duration::from_millis(300);
const REPEAT_MARGIN: Duration = Duration::from_secs(1);
const STAGE_POLL: Duration = Duration::from_secs(20);
const RESTART_AFTER: Duration = Duration::from_secs(3);
const LISTENING_POLL: Duration = Duration::from_millis(500);
const REPLACED_PATIENCE: Duration = Duration::from_millis(2500);
const SILENCE_PATIENCE: Duration = Duration::from_secs(5);
const MAX_SILENT_SONGS: usize = 4;
const QUEUE_LENGTH: usize = 50;
const MOST_DODGES: usize = 3;

type ClientResult = Result<(), ClientError>;

pub fn run(
    store: &Store,
    client: &Client,
    commands: &Receiver<Command>,
    deck: Deck,
    notify: impl Fn(Event) + Sync,
) {
    let Some((engine, early)) = start(store, commands, &notify) else {
        return;
    };
    let refreshing = Arc::new(AtomicBool::new(true));
    let (updates, allowed) = (store.clone(), Arc::clone(&refreshing));
    thread::spawn(move || {
        thread::sleep(UPDATE_DELAY);
        if allowed.load(Ordering::Relaxed) {
            let _ = updates.refresh();
        }
    });
    let limit = AtomicUsize::new(DEFAULT_MEMORY);
    let (stop, stopped) = mpsc::channel();
    let (shared_engine, shared_notify, shared_limit) = (&engine, &notify, &limit);
    let Deck {
        orders,
        queue,
        scope: sound,
    } = deck;
    let (mixer_orders, sound) = (orders.clone(), &*sound);
    thread::scope(|scope| {
        scope.spawn(move || {
            governor::run(shared_engine, shared_limit, &stopped, |bytes| {
                shared_notify(Event::Memory(bytes));
            });
        });
        let mixing = scope.spawn(move || {
            let mixer = Mixer {
                orders: mixer_orders,
                scope: sound,
            };
            host::mix(
                || shared_engine.processes(),
                &queue,
                mixer,
                |report| {
                    shared_notify(Event::Sound(report));
                },
            );
        });
        let mut worker = Worker::new(&engine, client, &limit, &notify);
        worker.refreshing = refreshing;
        for command in early {
            worker.receive(command);
        }
        worker.serve(commands);
        drop(stop);
        let _ = orders.send(Order::Stop);
        let _ = mixing.join();
        engine.shut_down();
    });
}

fn start(
    store: &Store,
    commands: &Receiver<Command>,
    notify: &impl Fn(Event),
) -> Option<(Engine, Vec<Command>)> {
    let mut early: Vec<Command> = commands.try_iter().collect();
    if early.iter().any(|command| matches!(command, Command::Quit)) {
        return None;
    }
    let mut beside = early
        .iter()
        .any(|command| matches!(command, Command::KeepRival));
    loop {
        if !beside && host::has_rival() {
            notify(Event::Rival);
            match decision(commands, &mut early)? {
                Command::KeepRival => beside = true,
                Command::RemoveRival => {
                    if let Err(error) = host::remove_rival() {
                        notify(Event::Unavailable(error.to_string()));
                        decision(commands, &mut early)?;
                    }
                }
                _ => {}
            }
            continue;
        }
        let cache_limit = early
            .iter()
            .rev()
            .find_map(|command| match command {
                Command::LimitCache(limit) => Some(*limit),
                _ => None,
            })
            .unwrap_or(DEFAULT_CACHE);
        let fresh = !store.is_ready();
        let engine = store
            .prepare(|percent| notify(Event::Installing(percent)))
            .and_then(|()| {
                if fresh {
                    notify(Event::Installed(store.engine()));
                }
                Engine::launch(&store.engine(), cache_limit)
            });
        match engine {
            Ok(engine) => return Some((engine, early)),
            Err(error @ HostError::Crowded) => {
                beside = false;
                notify(Event::Unavailable(error.to_string()));
            }
            Err(error) => notify(Event::Unavailable(error.to_string())),
        }
        decision(commands, &mut early)?;
    }
}

fn decision(commands: &Receiver<Command>, early: &mut Vec<Command>) -> Option<Command> {
    loop {
        match commands.recv() {
            Ok(Command::Quit) | Err(_) => return None,
            Ok(command @ (Command::Retry | Command::KeepRival | Command::RemoveRival)) => {
                return Some(command);
            }
            Ok(command) => early.push(command),
        }
    }
}

struct Worker<'a, N> {
    engine: &'a Engine,
    limit: &'a AtomicUsize,
    client: &'a Client,
    notify: &'a N,
    clock: Clock,
    playback: Playback,
    connection: Connection,
    launched: Instant,
    heard: String,
    awaited: Option<Instant>,
    sequence: Option<Sequence>,
    context: Context,
    settled: bool,
    guests: VecDeque<Song>,
    saved: HashMap<String, bool>,
    queued: Option<Song>,
    upcoming: Upcoming,
    stage_checked: Instant,
    outlets: Vec<Outlet>,
    moving: Option<Move>,
    starting: Option<Start>,
    ear: Option<Ear>,
    listening: Option<Instant>,
    silent: HashSet<String>,
    silent_in_a_row: Vec<String>,
    modes_sent: bool,
    modes_waiting: bool,
    loudness: Loudness,
    returned: Option<Instant>,
    skip_silent: bool,
    refreshing: Arc<AtomicBool>,
    resuming: bool,
    held: Vec<Command>,
    recalled: Option<Moment>,
    unproven: Option<Duration>,
    bans: Arc<Bans>,
    dodges: usize,
    ended: bool,
    active: Instant,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Connection {
    Starting,
    LoggedOut,
    LoggingIn,
    Ready,
}

enum Upcoming {
    Unknown,
    Known(Option<Song>),
}

impl<'a, N: Fn(Event)> Worker<'a, N> {
    fn new(engine: &'a Engine, client: &'a Client, limit: &'a AtomicUsize, notify: &'a N) -> Self {
        Self {
            engine,
            limit,
            client,
            notify,
            clock: Clock::default(),
            playback: Playback::default(),
            connection: Connection::Starting,
            launched: Instant::now(),
            heard: String::new(),
            awaited: None,
            sequence: None,
            context: Context::default(),
            settled: false,
            guests: VecDeque::new(),
            saved: HashMap::new(),
            queued: None,
            upcoming: Upcoming::Unknown,
            stage_checked: Instant::now(),
            outlets: Vec::new(),
            moving: None,
            starting: None,
            ear: Ear::open(),
            listening: None,
            silent: HashSet::new(),
            silent_in_a_row: Vec::new(),
            modes_sent: false,
            modes_waiting: false,
            loudness: Loudness::default(),
            returned: None,
            skip_silent: true,
            refreshing: Arc::default(),
            resuming: false,
            held: Vec::new(),
            recalled: None,
            unproven: None,
            bans: Arc::default(),
            dodges: 0,
            ended: false,
            active: Instant::now(),
        }
    }

    fn serve(mut self, commands: &Receiver<Command>) {
        let mut postponed = None;
        loop {
            let received = match postponed.take() {
                Some(command) => Ok(command),
                None => commands.recv_timeout(self.poll_delay()),
            };
            match received {
                Ok(Command::Quit) | Err(RecvTimeoutError::Disconnected) => {
                    self.report(Self::forget_sequence);
                    return;
                }
                Ok(command) => {
                    self.active = Instant::now();
                    let (command, next) = latest(command, commands);
                    postponed = next;
                    self.receive(command);
                }
                Err(RecvTimeoutError::Timeout) => self.poll(),
            }
        }
    }

    fn receive(&mut self, command: Command) {
        match command {
            Command::SkipSilent(skip) => self.skip_silent = skip,
            Command::LimitMemory(mebibytes) => self.limit.store(mebibytes, Ordering::Relaxed),
            Command::LimitCache(mebibytes) => self.engine.cache().limit(mebibytes),
            Command::EmptyCache => self.empty_cache(),
            Command::Recall(moment) => self.recalled = Some(moment),
            Command::Ban(bans) => self.ban(bans),
            Command::RefreshEngine(allowed) => self.refreshing.store(allowed, Ordering::Relaxed),
            Command::LogIn => self.log_in(),
            Command::LogOut => self.log_out(),
            Command::Quit | Command::Retry | Command::KeepRival | Command::RemoveRival => {}
            command if self.connection == Connection::Ready => self.obey(command),
            command => self.hold(command),
        }
    }

    fn hold(&mut self, command: Command) {
        if self.connection != Connection::Starting || !command.can_wait() {
            return;
        }
        if command.starts_something() {
            self.held.clear();
        }
        if matches!(command, Command::SetVolume(_)) {
            self.held
                .retain(|held| !matches!(held, Command::SetVolume(_)));
        }
        self.held.push(command);
    }

    fn ban(&mut self, bans: Arc<Bans>) {
        self.bans = Arc::clone(&bans);
        if let Some(sequence) = &mut self.sequence {
            sequence.ban(bans);
        }
        if self.connection != Connection::Ready {
            return;
        }
        if self.sequence.is_some() {
            self.report(|worker| worker.match_queue().and_then(|()| worker.show_queue()));
        }
        if self.playback.playing && self.bans.covers_playing(&self.playback) {
            self.report(Self::next);
        }
    }

    fn log_in(&mut self) {
        if self.connection != Connection::LoggedOut {
            return;
        }
        self.restart(Appearance::Visible, Connection::LoggingIn);
        (self.notify)(Event::LoginOpened);
    }

    fn log_out(&mut self) {
        if self.connection != Connection::Ready {
            return;
        }
        self.report(Self::forget_sequence);
        self.engine.shut_down();
        if let Err(error) = host::forget_login() {
            (self.notify)(Event::Failure(error.to_string()));
        }
        self.restart(Appearance::Hidden, Connection::LoggedOut);
        self.playback = Playback::default();
        self.clock = Clock::default();
        self.publish();
        (self.notify)(Event::LoginRequired);
    }

    fn empty_cache(&mut self) {
        self.engine.cache().empty_next();
        if self.connection != Connection::Ready {
            return;
        }
        let position = self.clock.position(Instant::now());
        self.recalled = position.map(|position| Moment {
            uri: self.playback.uri.clone(),
            position_ms: milliseconds(position),
        });
        self.resuming = self.playback.playing;
        self.report(Self::forget_sequence);
        self.restart(Appearance::Hidden, Connection::Starting);
        self.playback = Playback::default();
        self.clock = Clock::default();
        self.publish();
    }

    fn restart(&mut self, appearance: Appearance, connection: Connection) {
        self.engine.shut_down();
        self.launched = Instant::now();
        self.connection = connection;
        self.sequence = None;
        self.queued = None;
        self.guests.clear();
        self.context = Context::default();
        self.upcoming = Upcoming::Unknown;
        self.modes_sent = false;
        self.awaited = None;
        self.starting = None;
        self.moving = None;
        self.returned = None;
        self.heard.clear();
        if let Err(error) = self.engine.relaunch(appearance) {
            (self.notify)(Event::Failure(error.to_string()));
        }
    }

    fn poll_delay(&self) -> Duration {
        match self.connection {
            Connection::Starting => return START_POLL,
            Connection::LoggedOut | Connection::LoggingIn => return LOGIN_POLL,
            Connection::Ready => {}
        }
        if self.awaited.is_some() || self.is_settling() {
            return AWAITING_POLL;
        }
        if !self.playback.playing {
            let idle = self.active.elapsed() > IDLE_AFTER;
            return if idle { IDLE_POLL } else { PAUSED_POLL };
        }
        if self.listening.is_some() || self.returned.is_some() {
            return LISTENING_POLL;
        }
        let duration = Duration::from_millis(self.playback.duration_ms);
        self.clock
            .position(Instant::now())
            .filter(|position| *position < duration)
            .map_or(PLAYING_POLL, |position| {
                PLAYING_POLL.min(duration.saturating_sub(position) + TRACK_END_MARGIN)
            })
    }

    fn connect(&mut self) {
        if self.client.is_logged_in().unwrap_or(false) {
            if self.connection == Connection::LoggingIn {
                self.restart(Appearance::Hidden, Connection::Starting);
                return;
            }
            self.connection = Connection::Ready;
            self.engine.give_back_claims();
            (self.notify)(Event::Ready);
            self.refresh_or_retry();
            if replace(&mut self.resuming, false) {
                self.obey(Command::SetPlaying(true));
            }
            for command in std::mem::take(&mut self.held) {
                self.obey(command);
            }
        } else if self.connection == Connection::Starting && self.launched.elapsed() > START_TIMEOUT
        {
            self.connection = Connection::LoggedOut;
            self.held.clear();
            self.engine.give_back_claims();
            (self.notify)(Event::LoginRequired);
        }
    }

    fn refresh_or_retry(&mut self) {
        let outcome = self
            .refresh()
            .and_then(|()| self.check_return())
            .and_then(|()| self.check_sound());
        if let Err(error) = outcome {
            self.heard.clear();
            (self.notify)(Event::Failure(error.to_string()));
        }
        if replace(&mut self.ended, false) {
            (self.notify)(Event::Ended);
        }
    }

    fn report(&mut self, action: impl FnOnce(&mut Self) -> ClientResult) {
        if let Err(error) = action(self) {
            (self.notify)(Event::Failure(error.to_string()));
        }
    }

    fn obey(&mut self, command: Command) {
        if let Err(error) = self.execute(command) {
            self.awaited = None;
            self.heard.clear();
            (self.notify)(Event::Failure(error.to_string()));
        }
    }

    fn poll(&mut self) {
        if self.engine.is_running() {
            if self.connection == Connection::Ready {
                self.follow_move();
                self.refresh_or_retry();
            } else {
                self.connect();
            }
            return;
        }
        if self.launched.elapsed() < RELAUNCH_INTERVAL {
            return;
        }
        self.restart(Appearance::Hidden, Connection::Starting);
    }

    fn execute(&mut self, command: Command) -> ClientResult {
        match command {
            Command::ShowQueue => self.show_queue(),
            Command::PlayContext { context, first } => self.play_context(context, first),
            Command::PlaySong {
                songs,
                index,
                context,
            } => self.play_list(songs, index, context),
            Command::PlayQueued { songs, index } => self.play_queued(songs, index),
            Command::Enqueue(song) => self.enqueue(*song),
            Command::PlayNext(song) => self.play_next(*song),
            Command::Unqueue { rank, uri } => self.unqueue(rank, &uri),
            Command::Rearrange { from, to, uri } => self.rearrange(from, to, &uri),
            Command::SavedChanged { uri, saved } => {
                if self.playback.uri == uri {
                    self.playback.saved = saved;
                    self.publish();
                }
                self.saved.insert(uri, saved);
                Ok(())
            }
            Command::SetPlaying(playing) if playing == self.playback.playing => Ok(()),
            Command::Toggle | Command::SetPlaying(_) => self.toggle(),
            Command::Next => self.next(),
            Command::Previous => self.previous(),
            Command::Seek(position_ms) => {
                let position = Duration::from_millis(position_ms);
                self.clock
                    .restart(position, self.playback.playing, Instant::now());
                self.unproven = self.unproven.map(|_| position);
                self.publish();
                self.client.seek(position_ms)
            }
            Command::SetVolume(level) => self.set_volume(level),
            Command::PlayOn(outlet) => self.play_on(outlet),
            Command::ShowOutlets => {
                let before = self.playback.clone();
                self.look_around();
                self.publish_if_changed(&before);
                Ok(())
            }
            Command::ToggleShuffle => self.toggle_shuffle(),
            Command::CycleRepeat => self.cycle_repeat(),
            _ => Ok(()),
        }
    }

    fn play_list(&mut self, songs: Arc<[Song]>, index: usize, context: Context) -> ClientResult {
        if index >= songs.len() {
            return Ok(());
        }
        self.line_up(songs, index, self.playback.shuffle);
        self.context = context;
        self.play_sequence()
    }

    fn line_up(&mut self, songs: Arc<[Song]>, index: usize, shuffled: bool) {
        let looping = self.playback.repeat == Repeat::Context;
        self.sequence = Sequence::new(songs, index, shuffled, looping);
        if let Some(sequence) = &mut self.sequence {
            sequence.skip_silent(self.silent.iter().cloned());
            sequence.ban(Arc::clone(&self.bans));
        }
    }

    fn play_queued(&mut self, songs: Arc<[Song]>, index: usize) -> ClientResult {
        let Some(song) = songs.get(index) else {
            return Ok(());
        };
        if self.sequence.is_some() && index < self.guests.len() {
            return self.play_guest(index);
        }
        let known = self
            .sequence
            .as_mut()
            .is_some_and(|sequence| sequence.jump_to(&song.uri));
        if known {
            return self.play_sequence();
        }
        let context = self.playback.context.clone();
        self.play_list(songs, index, context)
    }

    fn play_guest(&mut self, index: usize) -> ClientResult {
        let passed: Vec<Song> = self.guests.drain(..=index).collect();
        for song in &passed {
            self.client.dequeue(&song.uri)?;
        }
        if let Some(song) = passed.last() {
            self.announce(song);
            self.client.play(&song.uri)?;
            self.expect_change();
            self.guests.push_front(song.clone());
            self.settled = true;
        }
        Ok(())
    }

    fn enqueue(&mut self, song: Song) -> ClientResult {
        self.withdraw_queued()?;
        self.client.enqueue(&song.uri)?;
        self.guests.push_back(song);
        self.upcoming = Upcoming::Unknown;
        self.match_queue()?;
        self.show_queue()
    }

    fn play_next(&mut self, song: Song) -> ClientResult {
        self.seat_guests(|guests| guests.push_front(song))?;
        self.match_queue()?;
        self.show_queue()
    }

    fn seat_guests(&mut self, change: impl FnOnce(&mut VecDeque<Song>)) -> ClientResult {
        self.withdraw_queued()?;
        for guest in &self.guests {
            self.client.dequeue(&guest.uri)?;
        }
        change(&mut self.guests);
        self.upcoming = Upcoming::Unknown;
        self.guests
            .iter()
            .try_for_each(|guest| self.client.enqueue(&guest.uri))
    }

    fn rearrange(&mut self, from: usize, to: usize, uri: &str) -> ClientResult {
        let count = self.guests.len();
        let guest = self.guests.get(from).is_some_and(|song| song.uri == uri);
        let Some(sequence) = &mut self.sequence else {
            return self.show_queue();
        };
        if guest {
            self.seat_guests(|guests| {
                if let Some(song) = guests.remove(from) {
                    guests.insert(to.min(count - 1), song);
                }
            })?;
        } else if from >= count && sequence.is_next(from - count, uri) {
            if to >= count {
                sequence.rearrange(from - count, to - count);
            } else if let Some(song) = sequence.take(from - count) {
                self.seat_guests(|guests| guests.insert(to, song))?;
            }
            self.upcoming = Upcoming::Unknown;
        }
        self.match_queue()?;
        self.show_queue()
    }

    fn unqueue(&mut self, rank: usize, uri: &str) -> ClientResult {
        let count = self.guests.len();
        if self.guests.get(rank).is_some_and(|song| song.uri == uri) {
            self.client.dequeue(uri)?;
            self.guests.remove(rank);
        } else if let Some(sequence) = &mut self.sequence {
            if rank >= count && sequence.is_next(rank - count, uri) {
                sequence.withdraw(rank - count);
            }
        } else {
            self.client.withdraw(rank, uri)?;
        }
        self.upcoming = Upcoming::Unknown;
        self.match_queue()?;
        self.show_queue()
    }

    fn dodge_banned(&mut self) -> ClientResult {
        if self.sequence.is_some() || !self.bans.covers_playing(&self.playback) {
            self.dodges = 0;
            return Ok(());
        }
        if self.is_away() {
            return Ok(());
        }
        if self.dodges >= MOST_DODGES {
            if self.dodges == MOST_DODGES {
                self.dodges += 1;
                (self.notify)(Event::Failure(
                    "Trop de titres bloqués à la suite, la lecture continue".to_owned(),
                ));
            }
            return Ok(());
        }
        self.dodges += 1;
        self.next()
    }

    fn show_queue(&self) -> ClientResult {
        let mut songs: Vec<Song> = match &self.sequence {
            Some(sequence) => self
                .guests
                .iter()
                .chain(sequence.remaining())
                .take(QUEUE_LENGTH)
                .cloned()
                .collect(),
            None => self.client.queue()?,
        };
        for song in &mut songs {
            song.saved = self.is_saved(song);
        }
        (self.notify)(Event::Queue {
            songs,
            movable: self.sequence.is_some(),
        });
        Ok(())
    }

    fn is_saved(&self, song: &Song) -> bool {
        self.saved.get(&song.uri).copied().unwrap_or(song.saved)
    }

    fn toggle(&mut self) -> ClientResult {
        let playing = !self.playback.playing;
        self.playback.playing = playing;
        self.clock.set_playing(playing, Instant::now());
        self.publish();
        self.starting = None;
        if playing {
            self.expect_start();
            self.client.resume()?;
            self.unproven
                .take()
                .map_or(Ok(()), |position| self.client.seek(milliseconds(position)))
        } else {
            self.client.pause()
        }
    }

    fn play_context(&mut self, context: Context, first: Option<Box<Song>>) -> ClientResult {
        self.sequence = None;
        self.context = context;
        let first = first.filter(|song| song.uri.is_empty() || !self.playback.shuffle);
        if let Some(song) = &first {
            self.announce(song);
        }
        self.send_modes();
        self.client.play(&self.context.uri)?;
        self.expect_change();
        self.upcoming = Upcoming::Known(first.map(|song| *song));
        self.withdraw_queued()
    }

    fn next(&mut self) -> ClientResult {
        if self.playback.program == Program::Advertisement {
            return Ok(());
        }
        if !self.guests.is_empty() {
            self.client.next()?;
            self.expect_change();
            return Ok(());
        }
        let Some(sequence) = &self.sequence else {
            let predicted = match &mut self.upcoming {
                Upcoming::Known(song) => song.take(),
                Upcoming::Unknown => None,
            };
            if let Some(song) = &predicted {
                self.announce(song);
            }
            self.client.next()?;
            self.expect_change();
            self.upcoming = Upcoming::Known(predicted);
            return Ok(());
        };
        let Some(song) = sequence.upcoming().cloned() else {
            self.forget_sequence()?;
            self.client.next()?;
            self.expect_change();
            return Ok(());
        };
        self.announce(&song);
        self.client.next()?;
        self.expect_change();
        self.settled = false;
        if let Some(sequence) = &mut self.sequence {
            sequence.advance();
        }
        self.queued = None;
        self.match_queue()
    }

    fn previous(&mut self) -> ClientResult {
        if self.playback.program == Program::Advertisement {
            return Ok(());
        }
        let started = self
            .clock
            .position(Instant::now())
            .is_some_and(|position| position > RESTART_AFTER);
        if started {
            return self.execute(Command::Seek(0));
        }
        if self.sequence.as_mut().is_some_and(Sequence::step_back) {
            return self.play_sequence();
        }
        self.clock
            .restart(Duration::ZERO, self.playback.playing, Instant::now());
        self.publish();
        self.client.previous()?;
        self.expect_change();
        Ok(())
    }

    fn play_sequence(&mut self) -> ClientResult {
        let Some(song) = self
            .sequence
            .as_ref()
            .map(|sequence| sequence.current().clone())
        else {
            return Ok(());
        };
        self.starting = None;
        self.announce(&song);
        self.send_modes();
        self.client.play(&song.uri)?;
        self.expect_change();
        self.settled = false;
        self.match_queue()
    }

    fn match_queue(&mut self) -> ClientResult {
        let wanted = self.sequence.as_ref().and_then(Sequence::upcoming).cloned();
        if wanted.as_ref().map(|song| &song.uri) == self.queued.as_ref().map(|song| &song.uri) {
            return Ok(());
        }
        self.withdraw_queued()?;
        if let Some(song) = wanted {
            self.client.enqueue(&song.uri)?;
            self.preload(&song);
            self.queued = Some(song);
        }
        Ok(())
    }

    fn withdraw_queued(&mut self) -> ClientResult {
        match self.queued.take() {
            Some(song) => self.client.dequeue(&song.uri),
            None => Ok(()),
        }
    }

    fn forget_sequence(&mut self) -> ClientResult {
        self.sequence = None;
        self.context = Context::default();
        self.withdraw_queued()
    }

    fn preload(&self, song: &Song) {
        if let Some(cover) = &song.cover {
            (self.notify)(Event::Upcoming(cover.clone()));
        }
    }

    fn announce(&mut self, song: &Song) {
        let playback = &mut self.playback;
        playback.uri.clone_from(&song.uri);
        playback.title.clone_from(&song.name);
        playback.artists.clone_from(&song.artists);
        playback.cover.clone_from(&song.cover);
        playback.saved = self.saved.get(&song.uri).copied().unwrap_or(song.saved);
        playback.program = Program::Music;
        playback.playing = true;
        playback.context.clone_from(&self.context);
        let details = song.details.as_ref();
        playback.duration_ms = details.map_or(0, |details| details.duration_ms);
        playback.artist_uri = details.and_then(|details| details.artist_uri.clone());
        playback.album.clone_from(&song.album);
        self.clock.restart(Duration::ZERO, true, Instant::now());
        self.publish();
    }

    fn expect_change(&mut self) {
        self.awaited = Some(Instant::now());
        self.upcoming = Upcoming::Unknown;
    }

    fn refresh(&mut self) -> ClientResult {
        let current = self.client.current()?;
        match self.watch_start(current.as_ref().is_some_and(|now| now.is_playing)) {
            Waking::Waiting => return Ok(()),
            Waking::Stuck(position) => return self.wake(position),
            Waking::Over => {}
        }
        let expecting = match self.awaited {
            Some(since) if since.elapsed() < CHANGE_TIMEOUT => {
                if current.as_ref().is_none_or(|now| now.uri == self.heard) {
                    return Ok(());
                }
                true
            }
            Some(_) => {
                self.heard.clear();
                false
            }
            None => false,
        };
        self.awaited = None;
        let before = self.playback.clone();
        let Some(current) = current else {
            self.playback.playing = false;
            self.clock.set_playing(false, Instant::now());
            self.publish_if_changed(&before);
            return Ok(());
        };
        if current.uri == self.heard {
            self.playback.playing = current.is_playing;
            self.clock.set_playing(current.is_playing, Instant::now());
            self.name_context(&current);
            if self.is_repeated() {
                self.heard.clear();
                self.awaited = None;
                return self.meet_repeated(&current);
            }
            self.restart_loop();
            self.publish_if_changed(&before);
            self.rest();
            return Ok(());
        }
        let first = !expecting && self.heard.is_empty() && before.uri.is_empty();
        self.ended =
            !expecting && !first && !self.heard.is_empty() && before.program == Program::Music;
        self.heard.clone_from(&current.uri);
        if current.is_ad() {
            self.show_advertisement(current.is_playing);
            return Ok(());
        }
        let after_advertisement = before.program == Program::Advertisement;
        self.listening = Some(Instant::now());
        if !expecting && self.look_around() && self.is_stranger(&current) {
            self.guests.clear();
            let _ = self.forget_sequence();
        }
        if self.is_guest(&current, expecting) {
            let guest = self.guests.pop_front();
            self.settled = true;
            self.show_song(&current, guest, first);
            return Ok(());
        }
        let requested = expecting && !self.settled;
        let known = match self.recognise(&current, after_advertisement, expecting) {
            Step::Restore => return self.play_sequence(),
            Step::Advance => {
                self.queued = None;
                self.guests.clear();
                true
            }
            Step::Stay => self.sequence.as_ref().is_some_and(|sequence| {
                requested || sequence.is_current(&current.uri, &current.description)
            }),
        };
        self.settled = true;
        let song = self
            .sequence
            .as_ref()
            .filter(|_| known)
            .map(|sequence| sequence.current().clone())
            .or_else(|| self.take_expected(&current));
        self.show_song(&current, song, first);
        self.match_queue()?;
        if first {
            return Ok(());
        }
        self.dodge_banned()
    }

    fn is_repeated(&self) -> bool {
        let duration = Duration::from_millis(self.playback.duration_ms);
        let finished = !duration.is_zero()
            && self
                .clock
                .position(Instant::now())
                .is_some_and(|position| position >= duration + REPEAT_MARGIN);
        let twin = self.guests.front().or_else(|| {
            self.sequence
                .as_ref()
                .filter(|_| self.playback.repeat != Repeat::Track)
                .and_then(Sequence::upcoming)
        });
        finished && self.settled && twin.is_some_and(|song| song.uri == self.playback.uri)
    }

    fn meet_repeated(&mut self, current: &Current) -> ClientResult {
        self.heard.clone_from(&current.uri);
        self.ended = true;
        let song = self.guests.pop_front().or_else(|| {
            let sequence = self.sequence.as_mut()?;
            self.queued = None;
            sequence.advance().then(|| sequence.current().clone())
        });
        if let Some(song) = song {
            self.announce(&song);
        }
        self.match_queue()
    }

    fn is_stranger(&self, current: &Current) -> bool {
        let heard = |song: &Song| is_heard(song, &current.uri, &current.description);
        self.sequence.as_ref().is_some_and(|sequence| {
            !heard(sequence.current()) && !sequence.upcoming().is_some_and(heard)
        }) && !self.guests.front().is_some_and(heard)
    }

    fn is_guest(&self, current: &Current, expecting: bool) -> bool {
        let Some(guest) = self.guests.front() else {
            return false;
        };
        if is_heard(guest, &current.uri, &current.description) {
            return true;
        }
        self.sequence.as_ref().is_some_and(|sequence| {
            let requested = expecting && !self.settled;
            !requested && sequence.follow(&current.uri, &current.description, true) == Step::Restore
        })
    }

    fn name_context(&mut self, current: &Current) {
        if self.sequence.is_none() && self.context.name.is_empty() {
            self.playback
                .context
                .name
                .clone_from(&current.context_description);
        }
    }

    fn restart_loop(&mut self) {
        let duration = Duration::from_millis(self.playback.duration_ms);
        let now = Instant::now();
        let looping = self.playback.repeat == Repeat::Track
            || self.sequence.as_ref().is_some_and(|sequence| {
                sequence
                    .upcoming()
                    .is_some_and(|song| song.uri == sequence.current().uri)
            });
        if let Some(position) = self.clock.position(now)
            && looping
            && !duration.is_zero()
            && position >= duration
        {
            self.clock
                .restart(position.saturating_sub(duration), true, now);
            self.ended = true;
            self.publish();
        }
    }

    fn take_expected(&mut self, current: &Current) -> Option<Song> {
        if self.sequence.is_some() {
            return None;
        }
        match replace(&mut self.upcoming, Upcoming::Unknown) {
            Upcoming::Known(song) => song.filter(|song| {
                !song.uri.is_empty() && is_heard(song, &current.uri, &current.description)
            }),
            Upcoming::Unknown => None,
        }
    }

    fn check_sound(&mut self) -> ClientResult {
        let (Some(since), Some(ear)) = (self.listening, &self.ear) else {
            return Ok(());
        };
        if self.playback.program == Program::Advertisement {
            self.listening = None;
            return Ok(());
        }
        if !self.skip_silent {
            self.listening = None;
            return Ok(());
        }
        if !self.playback.playing || self.awaited.is_some() {
            self.listening = Some(Instant::now());
            return Ok(());
        }
        if ear.hears(&self.engine.processes()) {
            self.listening = None;
            if self.is_away() {
                self.look_around();
                self.publish();
            }
            self.silent_in_a_row.clear();
            if self.silent.remove(&self.playback.uri)
                && let Some(sequence) = &mut self.sequence
            {
                sequence.forgive(slice::from_ref(&self.playback.uri));
            }
            return Ok(());
        }
        let patience = if self.heard == self.playback.uri {
            SILENCE_PATIENCE
        } else {
            REPLACED_PATIENCE
        };
        if since.elapsed() < patience {
            return Ok(());
        }
        self.listening = None;
        if self.look_around() {
            self.silent_in_a_row.clear();
            self.publish();
            return Ok(());
        }
        let uri = self.playback.uri.clone();
        self.silent_in_a_row.push(uri.clone());
        if self.silent_in_a_row.len() > MAX_SILENT_SONGS {
            let wronged = std::mem::take(&mut self.silent_in_a_row);
            self.silent.retain(|uri| !wronged.contains(uri));
            if let Some(sequence) = &mut self.sequence {
                sequence.forgive(&wronged);
            }
            (self.notify)(Event::Failure(
                "Aucun son ne sort de Spotify pour le moment".to_owned(),
            ));
            return self.toggle();
        }
        if let Some(sequence) = &mut self.sequence {
            sequence.skip_silent([uri.clone()]);
        }
        self.silent.insert(uri);
        let title = &self.playback.title;
        (self.notify)(Event::Failure(format!(
            "« {title} » est un clip vidéo sans son ici : titre suivant"
        )));
        self.next()
    }

    fn recognise(&mut self, current: &Current, after_advertisement: bool, expecting: bool) -> Step {
        let Some(sequence) = &mut self.sequence else {
            return Step::Stay;
        };
        if expecting && !self.settled {
            return Step::Stay;
        }
        let step = sequence.follow(&current.uri, &current.description, after_advertisement);
        let moves = step == Step::Advance || (step == Step::Restore && self.settled);
        if moves && !sequence.advance() {
            self.sequence = None;
            self.queued = None;
            self.context = Context::default();
            return Step::Stay;
        }
        step
    }

    fn show_advertisement(&mut self, playing: bool) {
        self.unproven = None;
        self.clock.restart(Duration::ZERO, playing, Instant::now());
        self.playback = Playback {
            title: "Publicité".to_owned(),
            artists: vec!["La musique reprend juste après".to_owned()],
            program: Program::Advertisement,
            playing,
            uri: String::new(),
            artist_uri: None,
            album: String::new(),
            cover: None,
            duration_ms: 0,
            saved: false,
            ..self.playback.clone()
        };
        self.publish();
    }

    fn show_song(&mut self, current: &Current, song: Option<Song>, first: bool) {
        let announced = self.playback.program == Program::Music
            && (current.uri == self.playback.uri
                || song
                    .as_ref()
                    .is_some_and(|song| song.uri == self.playback.uri));
        let detailed = song.filter(|song| song.details.is_some());
        if let Some(song) = &detailed {
            if !announced {
                self.announce(song);
            }
        } else {
            let identity = if announced {
                self.playback.uri.clone()
            } else {
                current.uri.clone()
            };
            let song = self.describe(current, identity);
            let position = self.clock.position(Instant::now()).filter(|_| announced);
            self.announce(&song);
            if let Some(position) = position {
                self.clock
                    .restart(position, current.is_playing, Instant::now());
            }
        }
        if first {
            self.clock = Clock::default();
            if !current.is_playing {
                let position = self.recalled_position();
                self.clock.restart(position, false, Instant::now());
                self.unproven = Some(position);
            }
        }
        self.playback.playing = current.is_playing;
        self.clock.set_playing(current.is_playing, Instant::now());
        self.name_context(current);
        self.publish();
        self.rest();
    }

    fn recalled_position(&mut self) -> Duration {
        let Playback {
            uri, duration_ms, ..
        } = &self.playback;
        self.recalled
            .take()
            .filter(|moment| moment.uri == *uri && moment.position_ms < *duration_ms)
            .map(|moment| Duration::from_millis(moment.position_ms))
            .unwrap_or_default()
    }

    fn describe(&self, current: &Current, identity: String) -> Song {
        let uris = [identity.as_str()];
        let (entities, saved) = thread::scope(|scope| {
            let entities = scope.spawn(|| self.client.lookup(&uris));
            let saved = current.is_track() && self.client.is_saved(&identity).unwrap_or_default();
            (join(entities), saved)
        });
        let mut song = Song {
            name: current.description.clone(),
            saved,
            ..Song::default()
        };
        if let Some(entity) = entities.ok().and_then(|found| found.into_iter().next()) {
            song.name.clone_from(&entity.name);
            song.describe(&entity);
        }
        song.uri = identity;
        song
    }

    fn rest(&mut self) {
        self.send_waiting_modes();
        if self.playback.volume.is_none() || self.stage_checked.elapsed() > STAGE_POLL {
            let before = self.playback.volume;
            self.look_around();
            if before != self.playback.volume {
                self.publish();
            }
        }
        if self.sequence.is_none() && matches!(self.upcoming, Upcoming::Unknown) {
            let next = self.next_in_context();
            if let Some(song) = &next {
                self.preload(song);
            }
            self.upcoming = Upcoming::Known(next);
        }
    }

    fn next_in_context(&self) -> Option<Song> {
        let mut song = self.client.queue().ok()?.into_iter().next()?;
        let uri = song.uri.clone();
        let entity = self.client.lookup(&[&uri]).ok()?.into_iter().next();
        if let Some(entity) = entity {
            song.artists.clear();
            song.describe(&entity);
        }
        song.saved = self.client.is_saved(&uri).unwrap_or_default();
        Some(song)
    }

    fn publish_if_changed(&mut self, before: &Playback) {
        if self.playback != *before {
            self.active = Instant::now();
            self.publish();
        }
    }

    fn publish(&mut self) {
        let mut playback = self.playback.clone();
        playback.position_ms = self.clock.position(Instant::now()).map(milliseconds);
        (self.notify)(Event::Playback(Box::new(playback)));
    }
}

pub fn milliseconds(duration: Duration) -> u64 {
    u64::try_from(duration.as_millis()).unwrap_or(u64::MAX)
}

fn latest(command: Command, commands: &Receiver<Command>) -> (Command, Option<Command>) {
    let mut latest = command;
    while matches!(latest, Command::SetVolume(_) | Command::Seek(_)) {
        match commands.try_recv() {
            Ok(next) if discriminant(&next) == discriminant(&latest) => latest = next,
            Ok(next) => return (latest, Some(next)),
            Err(_) => break,
        }
    }
    (latest, None)
}
