use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use slint::{ComponentHandle, Global, SharedString, Timer, TimerMode};

use super::View;
use super::history::Place;
use crate::catalog::Query;
use crate::host::{MediaKey, MediaPanel, Taskbar};
use crate::player::Command;
use crate::ui::{Actions, AppWindow};
use crate::window;

const SECOND_LOOK: Duration = Duration::from_secs(30);

type SharedView = Rc<RefCell<View>>;

pub fn connect(view: &SharedView) {
    let window = view.borrow().window.clone_strong();
    let actions = Actions::get(&window);
    connect_navigation(view, &actions);
    connect_player(view, &actions);
    connect_songs(view, &actions);
    connect_library(view, &actions);
    window::connect(&window);
    connect_media_keys(view, &window);
    view.borrow()
        .second_look
        .start(TimerMode::Repeated, SECOND_LOOK, on(view, View::look_again));
}

fn on(view: &SharedView, action: fn(&mut View)) -> impl Fn() + 'static {
    let weak = Rc::downgrade(view);
    move || {
        if let Some(view) = weak.upgrade() {
            action(&mut view.borrow_mut());
        }
    }
}

fn on_text(view: &SharedView, action: fn(&mut View, &str)) -> impl Fn(SharedString) + 'static {
    let weak = Rc::downgrade(view);
    move |text| {
        if let Some(view) = weak.upgrade() {
            action(&mut view.borrow_mut(), &text);
        }
    }
}

fn connect_navigation(view: &SharedView, actions: &Actions) {
    actions.on_go_home(on(view, |view| view.go(Place::Home)));
    actions.on_go_back(on(view, View::go_back));
    actions.on_go_forward(on(view, View::go_forward));
    actions.on_toggle_lyrics(on(view, |view| {
        if view.history.current() == &Place::Lyrics {
            view.go_back();
        } else {
            view.go(Place::Lyrics);
        }
    }));
    actions.on_retry(on(view, View::arrive));
    actions.on_open(on_text(view, View::open));
    actions.on_open_artist_of(on_text(view, |view, uri| view.open_related(uri, true)));
    actions.on_open_album_of(on_text(view, |view, uri| view.open_related(uri, false)));
    actions.on_search(on_text(view, |view, text| {
        view.go(Place::Search(text.trim().to_owned()));
    }));
    actions.on_open_account(on(view, |view| view.go(Place::Account)));
    actions.on_open_profile(on(view, |view| view.go(Place::Profile)));
    actions.on_open_settings(on(view, |view| view.go(Place::Settings)));
    actions.on_save_preferences(on(view, View::save_preferences));
    actions.on_log_in(on(view, |view| view.order(Command::LogIn)));
    actions.on_log_out(on(view, |view| view.order(Command::LogOut)));
    actions.on_restart(on(view, |view| view.order(Command::Retry)));
}

fn connect_player(view: &SharedView, actions: &Actions) {
    actions.on_play_context(on_text(view, View::play_context));
    actions.on_refresh_queue(on(view, |view| view.order(Command::ShowQueue)));
    actions.on_toggle(on(view, |view| view.order(Command::Toggle)));
    actions.on_next(on(view, |view| view.order(Command::Next)));
    actions.on_previous(on(view, |view| view.order(Command::Previous)));
    actions.on_toggle_shuffle(on(view, |view| view.order(Command::ToggleShuffle)));
    actions.on_cycle_repeat(on(view, |view| view.order(Command::CycleRepeat)));
    actions.on_enqueue(on_text(view, View::enqueue));
    let commands = view.borrow().commands.clone();
    actions.on_seek(move |position| {
        if let Ok(position) = u64::try_from(position) {
            let _ = commands.send(Command::Seek(position));
        }
    });
    let commands = view.borrow().commands.clone();
    actions.on_set_volume(move |level| {
        let _ = commands.send(Command::SetVolume(level));
    });
}

fn connect_media_keys(view: &SharedView, window: &AppWindow) {
    let weak = Rc::downgrade(view);
    let commands = view.borrow().commands.clone();
    window::when_native(window, move |handle| {
        let press = move |key| {
            let _ = commands.send(match key {
                MediaKey::Play => Command::SetPlaying(true),
                MediaKey::Pause => Command::SetPlaying(false),
                MediaKey::Toggle => Command::Toggle,
                MediaKey::Next => Command::Next,
                MediaKey::Previous => Command::Previous,
            });
        };
        let media = MediaPanel::attach(handle, press.clone());
        let taskbar = Taskbar::attach(handle, press);
        if let Some(view) = weak.upgrade() {
            let mut view = view.borrow_mut();
            view.media = media;
            view.taskbar = taskbar;
            view.show_outside();
        }
    });
}

fn connect_songs(view: &SharedView, actions: &Actions) {
    let weak = Rc::downgrade(view);
    actions.on_play_song(move |source, index| {
        if let (Some(view), Ok(index)) = (weak.upgrade(), usize::try_from(index)) {
            view.borrow_mut().play_song(source, index);
        }
    });
    let weak = Rc::downgrade(view);
    actions.on_songs_visible(move |source, first| {
        let weak = weak.clone();
        Timer::single_shot(Duration::ZERO, move || {
            if let (Some(view), Ok(first)) = (weak.upgrade(), usize::try_from(first)) {
                view.borrow_mut().reveal(source, first);
            }
        });
    });
}

fn connect_library(view: &SharedView, actions: &Actions) {
    actions.on_create_playlist(on_text(view, |view, song| {
        let song = (!song.is_empty()).then(|| song.to_owned());
        view.ask(Query::CreatePlaylist(song));
    }));
    let weak = Rc::downgrade(view);
    actions.on_filter_library(move |_| {
        if let Some(view) = weak.upgrade() {
            view.borrow_mut().show_library();
        }
    });
    let queries = view.borrow().queries.clone();
    actions.on_set_saved(move |uri, saved| {
        if !uri.is_empty() {
            let uri = uri.into();
            let _ = queries.send(Query::Save { uri, saved });
        }
    });
    let queries = view.borrow().queries.clone();
    actions.on_add_to_playlist(move |playlist, song| {
        let _ = queries.send(Query::AddToPlaylist {
            playlist: playlist.into(),
            song: song.into(),
        });
    });
}
