mod catalog;
mod covers;
mod fonts;
mod governor;
mod host;
mod lyrics;
mod player;
mod settings;
mod spotify;
mod view;
mod window;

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
use std::rc::Rc;
use std::sync::mpsc::{self, Receiver};
use std::thread::{self, JoinHandle};

use slint::{ComponentHandle, Global};

use crate::catalog::Query;
use crate::covers::CoverKey;
use crate::host::{Instance, Store};
use crate::player::Command;
use crate::settings::Settings;
use crate::spotify::Client;
use crate::ui::{AppWindow, Session, Stage};
use crate::view::{Links, View};

const TITLE: &str = "Rustyfy";

thread_local! {
    static VIEW: RefCell<Option<Rc<RefCell<View>>>> = const { RefCell::new(None) };
}

pub fn run() -> Result<(), Box<dyn Error>> {
    let Some(_instance) = Instance::acquire(TITLE)? else {
        return Ok(());
    };
    let window = AppWindow::new()?;
    let (commands, command_queue) = mpsc::channel();
    let (queries, query_queue) = mpsc::channel();
    let (covers, cover_queue) = mpsc::channel();
    let (lyrics, lyrics_queue) = mpsc::channel();
    let links = Links {
        commands: commands.clone(),
        queries,
        covers,
        lyrics,
    };
    let store = Store::locate();
    let settings = Settings::load(store.as_ref().map(Store::settings));
    VIEW.set(Some(View::new(window.clone_strong(), links, settings)));
    spawn_covers(cover_queue);
    spawn_lyrics(lyrics_queue);
    let player = store.map(|store| {
        if store.is_ready() {
            fonts::dress(&window, &store.engine());
        }
        let client = Client::new(store.client());
        spawn_catalog(client.clone(), query_queue);
        spawn_player(store, client, command_queue)
    });
    if player.is_none() {
        Session::get(&window).set_stage(Stage::Failed);
    }
    window.run()?;
    window.hide()?;
    let installing = Session::get(&window).get_stage() == Stage::Installing;
    VIEW.set(None);
    drop(window);
    let _ = commands.send(Command::Quit);
    if let Some(player) = player.filter(|_| !installing) {
        let _ = player.join();
    }
    Ok(())
}

fn spawn_player(store: Store, client: Client, commands: Receiver<Command>) -> JoinHandle<()> {
    thread::spawn(move || {
        player::run(&store, &client, &commands, |event| {
            let _ = slint::invoke_from_event_loop(move || with_view(|view| view.apply(event)));
        });
    })
}

fn spawn_catalog(client: Client, queries: Receiver<Query>) {
    thread::spawn(move || {
        catalog::run(&client, &queries, |news| {
            let _ = slint::invoke_from_event_loop(move || with_view(|view| view.learn(news)));
        });
    });
}

fn spawn_covers(requests: Receiver<CoverKey>) {
    thread::spawn(move || {
        covers::run(requests, |key, artwork| {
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

fn with_view(action: impl FnOnce(&mut View)) {
    let view = VIEW.with_borrow(Clone::clone);
    if let Some(view) = view {
        action(&mut view.borrow_mut());
    }
}
