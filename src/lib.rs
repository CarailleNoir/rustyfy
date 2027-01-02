mod catalog;
mod covers;
mod discord;
mod equalizer;
mod fonts;
mod github;
mod governor;
mod host;
mod journal;
mod keepsake;
mod lyrics;
mod mixer;
mod pictures;
mod player;
mod safe;
mod settings;
mod spotify;
mod themes;
mod update;
mod view;
mod window;
mod words;

#[allow(
    clippy::all,
    clippy::pedantic,
    clippy::unwrap_used,
    clippy::expect_used
)]
mod ui {
    slint::include_modules!();
}

use std::cell::RefCell;
use std::error::Error;
use std::path::PathBuf;
use std::process;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use slint::{ComponentHandle, Global};

use crate::catalog::Query;
use crate::covers::CoverKey;
use crate::host::{Instance, Store};
use crate::mixer::Deck;
use crate::player::Command;
use crate::settings::Settings;
use crate::spotify::Client;
use crate::ui::{AppWindow, Session, Stage};
use crate::view::{Links, View};

const TITLE: &str = "Rustyfy";
const HANDOVER: Duration = Duration::from_secs(30);
const FAREWELL: Duration = Duration::from_secs(1);

thread_local! {
    static VIEW: RefCell<Option<Rc<RefCell<View>>>> = const { RefCell::new(None) };
}

pub fn run() -> Result<(), Box<dyn Error>> {
    #[cfg(windows)]
    if host::keeps_door() {
        return Ok(());
    }
    let patience = if std::env::args().any(|argument| argument == update::WAIT) {
        HANDOVER
    } else {
        Duration::ZERO
    };
    let Some(instance) = Instance::acquire(TITLE, patience)? else {
        return Ok(());
    };
    update::sweep();
    let window = AppWindow::new()?;
    let (commands, command_queue) = mpsc::channel();
    let (queries, query_queue) = mpsc::channel();
    let (covers, cover_queue) = mpsc::channel();
    let (lyrics, lyrics_queue) = mpsc::channel();
    let (discord, discord_queue) = mpsc::channel();
    let deck = Deck::default();
    let links = Links {
        commands: commands.clone(),
        queries,
        covers,
        lyrics,
        discord,
        sound: deck.orders.clone(),
        scope: Arc::clone(&deck.scope),
    };
    let store = Store::locate();
    let settings = Settings::load(store.as_ref().map(Store::settings));
    let view = View::new(window.clone_strong(), links, settings, store.clone());
    let restarting = view.borrow().restarting();
    VIEW.set(Some(view));
    let presence = spawn_discord(discord_queue);
    spawn_covers(store.as_ref().map(Store::covers), cover_queue);
    spawn_lyrics(lyrics_queue);
    let player = store.map(|store| {
        if store.is_ready() {
            fonts::dress(&window, &store.engine());
        }
        let client = Client::new(store.client());
        spawn_catalog(client.clone(), store.keepsake(), query_queue);
        spawn_player(store, client, command_queue, deck)
    });
    if player.is_none() {
        Session::get(&window).set_stage(Stage::Failed);
    }
    window.run()?;
    let installing = Session::get(&window).get_stage() == Stage::Installing;
    with_view(View::take_leave);
    let _ = commands.send(Command::Quit);
    let player = player.filter(|_| !installing);
    let restarting = restarting.get();
    let farewell = thread::spawn(move || see_off(player, &presence, restarting));
    window.hide()?;
    VIEW.set(None);
    drop(window);
    let _ = farewell.join();
    drop(instance);
    Ok(())
}

fn see_off(player: Option<JoinHandle<()>>, presence: &JoinHandle<()>, restarting: bool) -> ! {
    if let Some(player) = player {
        let _ = player.join();
    }
    let patience = Instant::now() + FAREWELL;
    while !presence.is_finished() && Instant::now() < patience {
        thread::sleep(FAREWELL / 50);
    }
    if restarting && let Ok(program) = std::env::current_exe() {
        let _ = process::Command::new(program).arg(update::WAIT).spawn();
    }
    process::exit(0)
}

fn spawn_player(
    store: Store,
    client: Client,
    commands: Receiver<Command>,
    deck: Deck,
) -> JoinHandle<()> {
    thread::spawn(move || {
        player::run(&store, &client, &commands, deck, |event| {
            let _ = slint::invoke_from_event_loop(move || with_view(|view| view.apply(event)));
        });
    })
}

fn spawn_catalog(client: Client, file: PathBuf, queries: Receiver<Query>) {
    thread::spawn(move || {
        catalog::run(&client, Some(file), &queries, |news| {
            let _ = slint::invoke_from_event_loop(move || with_view(|view| view.learn(news)));
        });
    });
}

fn spawn_covers(folder: Option<PathBuf>, requests: Receiver<CoverKey>) {
    thread::spawn(move || {
        covers::run(folder, requests, |key, artwork| {
            let _ =
                slint::invoke_from_event_loop(move || with_view(|view| view.hang(&key, artwork)));
        });
    });
}

fn spawn_lyrics(requests: Receiver<lyrics::Request>) {
    thread::spawn(move || {
        lyrics::run(&requests, |found| {
            let _ = slint::invoke_from_event_loop(move || {
                with_view(|view| view.show_lyrics(found));
            });
        });
    });
}

fn spawn_discord(messages: Receiver<discord::Message>) -> JoinHandle<()> {
    thread::spawn(move || {
        discord::run(&messages, |state| {
            let _ = slint::invoke_from_event_loop(move || {
                with_view(|view| view.show_discord(state));
            });
        });
    })
}

fn background<T: Send + 'static>(
    work: impl FnOnce() -> T + Send + 'static,
    finish: impl FnOnce(&mut View, T) + Send + 'static,
) {
    thread::spawn(move || {
        let outcome = work();
        let _ = slint::invoke_from_event_loop(move || with_view(|view| finish(view, outcome)));
    });
}

fn with_view(action: impl FnOnce(&mut View)) {
    let view = VIEW.with_borrow(Clone::clone);
    if let Some(view) = view {
        action(&mut view.borrow_mut());
    }
}
