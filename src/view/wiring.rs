use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use slint::{ComponentHandle, Global, SharedString, Timer, TimerMode};

use super::View;
use super::history::Place;
use super::staging::frost;
use crate::catalog::Query;
use crate::host::{MediaKey, MediaPanel, Taskbar};
use crate::player::Command;
use crate::ui::{Actions, AppWindow, Hand, Session, Stage};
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
    connect_playlists(view, &actions);
    connect_picks(view, &actions);
    connect_themes(view, &actions);
    connect_scene(view, &actions);
    connect_comforts(view, &actions);
    connect_palette(view, &actions);
    connect_equalizer(view, &actions);
    connect_editor(view, &actions);
    connect_system(view, &actions);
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

fn on_place(view: &SharedView, action: fn(&mut View, usize)) -> impl Fn(i32) + 'static {
    let weak = Rc::downgrade(view);
    move |place| {
        if let (Some(view), Ok(place)) = (weak.upgrade(), usize::try_from(place)) {
            action(&mut view.borrow_mut(), place);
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
    actions.on_keep_rival(on(view, |view| {
        Session::get(&view.window).set_stage(Stage::Starting);
        view.settings.beside_store = true;
        view.settings.save();
        view.order(Command::KeepRival);
    }));
    actions.on_remove_rival(on(view, |view| {
        Session::get(&view.window).set_stage(Stage::Starting);
        view.order(Command::RemoveRival);
    }));
}

fn connect_player(view: &SharedView, actions: &Actions) {
    actions.on_play_context(on_text(view, View::play_context));
    actions.on_refresh_queue(on(view, |view| view.order(Command::ShowQueue)));
    actions.on_toggle(on(view, View::toggle));
    actions.on_next(on(view, |view| view.order(Command::Next)));
    actions.on_refresh_outlets(on(view, |view| view.order(Command::ShowOutlets)));
    actions.on_play_on(on_text(view, |view, outlet| {
        view.order(Command::PlayOn(outlet.to_owned()));
    }));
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
            view.handle = Some(handle);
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
        view.create_playlist(song.into_iter().collect());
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
            content: vec![song.into()],
        });
    });
}

fn connect_playlists(view: &SharedView, actions: &Actions) {
    let weak = Rc::downgrade(view);
    actions.on_open_entry_menu(move |uri, left, top| {
        if let Some(view) = weak.upgrade() {
            view.borrow_mut().open_entry_menu(&uri, left, top);
        }
    });
    actions.on_edit_playlist(on_text(view, View::edit_playlist));
    actions.on_choose_picture(on(view, View::choose_picture));
    actions.on_save_playlist(on(view, View::save_playlist));
    actions.on_delete_entry(on_text(view, View::ask_deletion));
    actions.on_copy_link(on_text(view, View::copy_link));
    actions.on_refuse_move(on(view, |view| {
        view.notify("Enlève le tri et la recherche pour déplacer les titres");
    }));
    let weak = Rc::downgrade(view);
    actions.on_move_song(move |source, from, to, uri| {
        if let (Some(view), Ok(from), Ok(to)) =
            (weak.upgrade(), usize::try_from(from), usize::try_from(to))
        {
            view.borrow_mut().move_song(source, from, to, &uri);
        }
    });
    let weak = Rc::downgrade(view);
    actions.on_remove_song(move |position, uri| {
        if let (Some(view), Ok(position)) = (weak.upgrade(), usize::try_from(position)) {
            view.borrow_mut().remove_song(position, &uri);
        }
    });
}

fn connect_picks(view: &SharedView, actions: &Actions) {
    actions.on_pick_all(on(view, View::pick_all));
    actions.on_drop_picks(on(view, View::drop_picks));
    actions.on_gather_picks(on_text(view, View::gather_picks));
    actions.on_queue_picks(on(view, View::queue_picks));
    actions.on_remove_picks(on(view, View::remove_picks));
    let weak = Rc::downgrade(view);
    actions.on_save_picks(move |saved| {
        if let Some(view) = weak.upgrade() {
            view.borrow_mut().save_picks(saved);
        }
    });
    let weak = Rc::downgrade(view);
    actions.on_pick_song(move |source, row, extend, add| {
        if let (Some(view), Ok(row)) = (weak.upgrade(), usize::try_from(row)) {
            view.borrow_mut().pick_song(source, row, extend, add);
        }
    });
}

fn connect_comforts(view: &SharedView, actions: &Actions) {
    actions.on_arrange_songs(on(view, View::arrange_songs));
    actions.on_play_next(on_text(view, View::play_next));
    actions.on_block_song(on_text(view, View::block_song));
    actions.on_block_artist(on_text(view, View::block_artist));
    actions.on_unblock(on_text(view, View::unblock));
    actions.on_lift_ban(on_text(view, View::lift_ban));
    actions.on_open_blocked(on(view, |view| view.go(Place::Blocked)));
    actions.on_undo(on(view, View::undo));
    actions.on_find_twins(on_text(view, View::find_twins));
    actions.on_remove_twins(on(view, View::remove_twins));
    actions.on_copy_titles(on_text(view, |view, _| view.copy_titles()));
    actions.on_open_listening(on(view, |view| view.go(Place::Listening)));
    actions.on_refresh_listening(on(view, View::show_listening));
    actions.on_erase_listening(on(view, View::erase_listening));
    actions.on_open_listened(on_text(view, View::open_listened));
    actions.on_open_shortcuts(on(view, |view| view.go(Place::Shortcuts)));
    actions.on_toggle_immersive(on(view, View::toggle_immersive));
    actions.on_toggle_mini(on(view, View::toggle_mini));
    actions.on_filter_themes(on(view, View::show_themes));
    actions.on_surprise_theme(on(view, View::surprise_theme));
    actions.on_forget_night(on(view, View::forget_night));
    actions.on_find_places(on_text(view, View::find_places));
    let weak = Rc::downgrade(view);
    actions.on_choose_night(move |shelf, index| {
        if let Some(view) = weak.upgrade() {
            view.borrow_mut().choose_night(shelf, index);
        }
    });
    let weak = Rc::downgrade(view);
    actions.on_sleep_after(move |minutes| {
        if let Some(view) = weak.upgrade() {
            view.borrow_mut().sleep_after(minutes);
        }
    });
    let weak = Rc::downgrade(view);
    actions.on_sleep_later(move |minutes| {
        if let Some(view) = weak.upgrade() {
            view.borrow_mut().sleep_later(minutes);
        }
    });
    let weak = Rc::downgrade(view);
    actions.on_toggle_twin(move |index| {
        if let Some(view) = weak.upgrade() {
            view.borrow_mut().toggle_twin(index);
        }
    });
    let weak = Rc::downgrade(view);
    actions.on_unqueue(move |rank| {
        if let (Some(view), Ok(rank)) = (weak.upgrade(), usize::try_from(rank)) {
            view.borrow_mut().unqueue(rank);
        }
    });
}

fn connect_palette(view: &SharedView, actions: &Actions) {
    actions.on_open_palette(on(view, View::open_palette));
    actions.on_close_palette(on(view, View::close_palette));
    actions.on_search_palette(on_text(view, View::search_palette));
    let weak = Rc::downgrade(view);
    actions.on_run_palette(move |row| {
        if let Some(view) = weak.upgrade() {
            view.borrow_mut().run_palette(row);
        }
    });
}

fn connect_equalizer(view: &SharedView, actions: &Actions) {
    actions.on_open_equalizer(on(view, |view| view.go(Place::Equalizer)));
    actions.on_switch_equalizer(on(view, View::switch_equalizer));
    actions.on_settle_sound(on(view, View::settle_sound));
    actions.on_keep_sound(on_text(view, View::keep_sound));
    actions.on_toggle_steady(on(view, View::toggle_steady));
    actions.on_toggle_by_output(on(view, View::toggle_by_output));
    actions.on_draw_sound(on(view, |view| view.draw_sound()));
    actions.on_look_sound(on(view, View::look_at_sound));
    actions.on_search_headphones(on_text(view, View::search_headphones));
    actions.on_forget_headphone(on(view, View::forget_headphone));
    actions.on_choose_sound(on_place(view, View::choose_sound));
    actions.on_drop_sound(on_place(view, View::drop_sound));
    actions.on_choose_headphone(on_place(view, View::choose_headphone));
    let weak = Rc::downgrade(view);
    actions.on_compare_sound(move |original| {
        if let Some(view) = weak.upgrade() {
            view.borrow_mut().compare_sound(original);
        }
    });
    let weak = Rc::downgrade(view);
    actions.on_set_band(move |band, gain| {
        if let (Some(view), Ok(band)) = (weak.upgrade(), usize::try_from(band)) {
            view.borrow_mut().set_band(band, gain);
        }
    });
}

fn connect_scene(view: &SharedView, actions: &Actions) {
    actions.on_open_bench(on(view, View::open_bench));
    actions.on_open_guide(on(view, View::open_guide));
    actions.on_copy_guide(on(view, View::copy_guide));
    actions.on_try_example(on_text(view, View::try_text));
    actions.on_copy_example(on_text(view, View::copy_example));
    actions.on_search_guide(on_text(view, View::search_guide));
    actions.on_insert_setting(on_text(view, View::insert_setting));
    let weak = Rc::downgrade(view);
    actions.on_read_guide(move |chapter| {
        if let (Some(view), Ok(chapter)) = (weak.upgrade(), usize::try_from(chapter)) {
            view.borrow_mut().read_guide(chapter);
        }
    });
    actions.on_open_music_folder(on(view, View::open_music_folder));
    let weak = Rc::downgrade(view);
    actions.on_frost(move || {
        if let Some(view) = weak.upgrade() {
            frost(&view);
        }
    });
    actions.on_thaw(on(view, |view| view.thaw()));
    actions.on_redraw_scene(on(view, |view| {
        view.follow_blueprint();
        view.light_room();
    }));
}

fn connect_themes(view: &SharedView, actions: &Actions) {
    actions.on_open_themes(on(view, View::open_themes));
    actions.on_refresh_catalogue(on(view, View::fetch_catalogue));
    actions.on_new_theme(on(view, View::new_theme));
    actions.on_choose_wallpaper(on(view, View::choose_wallpaper));
    actions.on_remove_wallpaper(on(view, View::remove_wallpaper));
    actions.on_save_veil(on(view, View::save_veil));
    let weak = Rc::downgrade(view);
    actions.on_themes_visible(move |first, count| {
        if let Some(view) = weak.upgrade() {
            view.borrow_mut().show_tiles(first, count);
        }
    });
    let weak = Rc::downgrade(view);
    actions.on_wear_theme(move |shelf, index| {
        if let Some(view) = weak.upgrade() {
            view.borrow_mut().wear_theme(shelf, index);
        }
    });
    let weak = Rc::downgrade(view);
    actions.on_modify_theme(move |shelf, index| {
        if let Some(view) = weak.upgrade() {
            view.borrow_mut().modify_theme(shelf, index);
        }
    });
    let weak = Rc::downgrade(view);
    actions.on_delete_theme(move |index| {
        if let Some(view) = weak.upgrade() {
            view.borrow_mut().delete_theme(index);
        }
    });
}

fn connect_editor(view: &SharedView, actions: &Actions) {
    actions.on_save_theme(on(view, View::save_theme));
    actions.on_leave_editor(on(view, View::leave_editor));
    actions.on_publish_theme(on(view, View::publish_theme));
    actions.on_copy_theme(on(view, View::copy_theme));
    actions.on_paste_theme(on(view, View::paste_theme));
    actions.on_close_bench(on(view, View::close_bench));
    actions.on_untune(on_text(view, View::untune));
    actions.on_grow(on_text(view, View::grow));
    let weak = Rc::downgrade(view);
    actions.on_work(move |deed, which, key, hand| {
        weak.upgrade().map_or_else(Hand::default, |view| {
            view.borrow_mut().work(deed, which, &key, &hand)
        })
    });
    let weak = Rc::downgrade(view);
    actions.on_script(move || {
        weak.upgrade()
            .map_or_else(Hand::default, |view| view.borrow().script())
    });
    let weak = Rc::downgrade(view);
    actions.on_step(move |deed, which| {
        if let Some(view) = weak.upgrade() {
            view.borrow_mut().step(deed, which);
        }
    });
    let weak = Rc::downgrade(view);
    actions.on_tune(move |path, stop, value| {
        if let Some(view) = weak.upgrade() {
            view.borrow_mut().tune(&path, stop, &value);
        }
    });
    let weak = Rc::downgrade(view);
    actions.on_shade(move |path, stop, color, strength| {
        if let Some(view) = weak.upgrade() {
            view.borrow_mut().shade(&path, stop, color, strength);
        }
    });
    let weak = Rc::downgrade(view);
    actions.on_drop(move |path, index| {
        if let Some(view) = weak.upgrade() {
            view.borrow_mut().drop_item(&path, index);
        }
    });
    let weak = Rc::downgrade(view);
    actions.on_open_chapter(move |chapter| {
        if let (Some(view), Ok(chapter)) = (weak.upgrade(), usize::try_from(chapter)) {
            view.borrow_mut().open_chapter(chapter);
        }
    });
    let weak = Rc::downgrade(view);
    actions.on_open_member(move |member| {
        if let (Some(view), Ok(member)) = (weak.upgrade(), usize::try_from(member)) {
            view.borrow_mut().open_member(member);
        }
    });
}

fn connect_system(view: &SharedView, actions: &Actions) {
    actions.on_finish_setup(on(view, View::finish_setup));
    actions.on_clear_cache(on(view, View::clear_cache));
    actions.on_open_discord(on(view, |view| view.go(Place::Discord)));
    actions.on_save_discord(on(view, View::save_discord));
    actions.on_check_updates(on(view, |view| view.check_updates(true)));
    actions.on_install_update(on(view, View::install_update));
    actions.on_restart_application(on(view, View::restart));
    actions.on_open_site(on_text(view, View::open_account_site));
    actions.on_reload_site(on(view, View::reload_site));
    let weak = Rc::downgrade(view);
    actions.on_place_site(move |left, top, width, height| {
        if let Some(view) = weak.upgrade() {
            view.borrow_mut().place_site([left, top, width, height]);
        }
    });
}
