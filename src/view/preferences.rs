use std::rc::Rc;

use slint::{Global, ModelRc, SharedString, VecModel};

use super::history::Place;
use super::{Known, View};
use crate::background;
use crate::catalog::{Query, ShelfSlot};
use crate::covers::CoverSize;
use crate::host;
use crate::player::{Command, Moment, Playback, Program};
use crate::settings::UpdatePolicy;
use crate::spotify::{ItemKind, User};
use crate::ui::{
    Account, Library, Preferences, Queue, Session, ShelfRow, SidePanel, Site, UpdateMode, Updates,
};

const MEBIBYTE: u64 = 1024 * 1024;
const VERSION: &str = env!("CARGO_PKG_VERSION");

impl View {
    pub(super) fn present_settings(&mut self) {
        let view = Preferences::get(&self.window);
        let settings = &self.settings;
        view.set_lyrics(settings.lyrics);
        view.set_skip_silent(settings.skip_silent);
        view.set_playing_panel(settings.playing_panel);
        view.set_wide_library(settings.wide_library);
        view.set_memory_limit(i32::try_from(settings.memory_limit).unwrap_or_default());
        view.set_at_startup(host::starts_with_session());
        view.set_version(VERSION.into());
        view.set_cache_limit(i32::try_from(settings.cache_limit).unwrap_or_default());
        view.set_catalogue(settings.catalogue);
        view.set_introduced(settings.introduced);
        view.set_podcasts(settings.podcasts);
        view.set_journal(settings.journal);
        Site::get(&self.window).set_available(host::WebPanel::AVAILABLE);
        let updates = Updates::get(&self.window);
        updates.set_engine(settings.refresh_engine);
        updates.set_mode(match settings.updates {
            UpdatePolicy::Automatic => UpdateMode::Automatic,
            UpdatePolicy::Ask => UpdateMode::Ask,
            UpdatePolicy::Never => UpdateMode::Never,
        });
        Library::get(&self.window).set_expanded(settings.wide_library);
        Queue::get(&self.window).set_panel(if settings.playing_panel {
            SidePanel::Playing
        } else {
            SidePanel::Hidden
        });
        self.apply_settings();
    }

    pub(super) fn save_preferences(&mut self) {
        let view = Preferences::get(&self.window);
        self.settings.lyrics = view.get_lyrics();
        self.settings.skip_silent = view.get_skip_silent();
        self.settings.playing_panel = view.get_playing_panel();
        self.settings.wide_library = view.get_wide_library();
        if let Ok(limit) = usize::try_from(view.get_memory_limit()) {
            self.settings.memory_limit = limit;
        }
        if let Ok(limit) = u32::try_from(view.get_cache_limit()) {
            self.settings.cache_limit = limit;
        }
        self.settings.catalogue = view.get_catalogue();
        self.settings.journal = view.get_journal();
        if self.settings.podcasts != view.get_podcasts() {
            self.settings.podcasts = view.get_podcasts();
            self.show_shelves();
        }
        let updates = Updates::get(&self.window);
        self.settings.refresh_engine = updates.get_engine();
        self.settings.updates = match updates.get_mode() {
            UpdateMode::Automatic => UpdatePolicy::Automatic,
            UpdateMode::Ask => UpdatePolicy::Ask,
            UpdateMode::Never => UpdatePolicy::Never,
        };
        if view.get_at_startup() != host::starts_with_session() {
            host::set_startup(view.get_at_startup());
        }
        self.settings.save();
        self.apply_settings();
    }

    fn apply_settings(&mut self) {
        self.singing.enable(self.settings.lyrics);
        self.order(Command::SkipSilent(self.settings.skip_silent));
        self.order(Command::LimitMemory(self.settings.memory_limit));
        self.order(Command::LimitCache(self.settings.cache_limit));
        self.order(Command::RefreshEngine(self.settings.refresh_engine));
        if self.settings.beside_store {
            self.order(Command::KeepRival);
        }
    }

    pub(super) fn remember_moment(&mut self) {
        let position = self
            .position()
            .filter(|_| self.playback.program == Program::Music);
        self.settings.moment = position.map(|position| Moment {
            uri: self.playback.uri.clone(),
            position_ms: u64::try_from(position.as_millis()).unwrap_or_default(),
        });
        let heard = self.playback.program == Program::Music && !self.playback.uri.is_empty();
        self.settings.last = heard.then(|| Playback {
            artist_uri: None,
            playing: false,
            position_ms: self
                .settings
                .moment
                .as_ref()
                .map(|moment| moment.position_ms),
            ..self.playback.clone()
        });
        self.settings.save();
    }

    pub(super) fn recall_moment(&self) {
        if let Some(moment) = self.settings.moment.clone() {
            self.order(Command::Recall(moment));
        }
    }

    pub(super) fn finish_setup(&mut self) {
        self.settings.introduced = true;
        Preferences::get(&self.window).set_introduced(true);
        self.save_preferences();
        self.follow_update_policy();
    }

    pub(super) fn weigh_cache(&self) {
        Preferences::get(&self.window).set_cache("Calcul…".into());
        background(host::cache_used, |view, bytes| {
            let text = format!(
                "{} Mo de musique et de pages gardés, nettoyés au démarrage",
                bytes / MEBIBYTE
            );
            Preferences::get(&view.window).set_cache(text.into());
        });
    }

    pub(super) fn open_music_folder(&mut self) {
        if !host::music_folder().is_some_and(|folder| host::open(&folder)) {
            self.notify("Ce dossier n’existe pas encore");
        }
    }

    pub(super) fn clear_cache(&mut self) {
        self.order(Command::EmptyCache);
        self.drop_covers();
        Preferences::get(&self.window).set_cache("Nettoyage…".into());
        self.notify("Nettoyage, la lecture revient dans quelques secondes");
    }

    fn drop_covers(&self) {
        if let Some(store) = &self.store {
            let _ = std::fs::remove_dir_all(store.covers());
        }
    }

    pub(super) fn show_account(&mut self) {
        let view = Account::get(&self.window);
        view.set_name(self.user.display_name.as_str().into());
        view.set_username(self.user.username.as_str().into());
        view.set_plan(plan(&self.user.product).into());
        view.set_country(country(&self.user.country).into());
        let avatar = self.known.avatar.as_deref();
        view.set_picture(self.gallery.image(avatar, CoverSize::Large));
    }

    pub(super) fn show_profile(&self) {
        let count = |wanted| {
            self.library
                .iter()
                .filter(|item| ItemKind::of(&item.uri) == wanted)
                .count()
        };
        let own = ShelfRow {
            overline: SharedString::default(),
            title: "Vos playlists".into(),
            cards: self.own.model(),
        };
        let followed = [ShelfSlot::Artists, ShelfSlot::Albums]
            .into_iter()
            .filter_map(|slot| self.shelves.get(&slot))
            .map(super::Showcase::row);
        let shelves: VecModel<ShelfRow> = std::iter::once(own)
            .chain(followed)
            .filter(|row| slint::Model::row_count(&row.cards) > 0)
            .collect();
        let view = Account::get(&self.window);
        view.set_shelves(ModelRc::from(Rc::new(shelves)));
        view.set_summary(
            [
                counted(count(ItemKind::Playlist), "playlist", "playlists"),
                counted(count(ItemKind::Artist), "artiste suivi", "artistes suivis"),
                counted(count(ItemKind::Album), "album", "albums"),
            ]
            .join(" • ")
            .into(),
        );
    }

    pub(super) fn forget_user(&mut self) {
        self.user = User::default();
        self.library.clear();
        self.known = Known::default();
        self.shelves.clear();
        self.page = None;
        self.show_library();
        self.show_account();
        Session::get(&self.window).set_avatar(slint::Image::default());
        self.close_site();
        self.ask(Query::Forget);
        self.drop_covers();
        self.settings.last = None;
        self.settings.moment = None;
        self.settings.save();
        if let Some(store) = &self.store {
            let _ = std::fs::remove_dir_all(store.web());
        }
        self.go(Place::Home);
    }
}

fn counted(count: usize, one: &str, many: &str) -> String {
    format!("{count} {}", if count > 1 { many } else { one })
}

fn plan(product: &str) -> &str {
    match product {
        "free" | "open" => "Spotify Free",
        "premium" => "Spotify Premium",
        other => other,
    }
}

fn country(code: &str) -> &str {
    match code {
        "BE" => "Belgique",
        "CA" => "Canada",
        "CH" => "Suisse",
        "DE" => "Allemagne",
        "DZ" => "Algérie",
        "ES" => "Espagne",
        "FR" => "France",
        "GB" => "Royaume-Uni",
        "IT" => "Italie",
        "LU" => "Luxembourg",
        "MA" => "Maroc",
        "NL" => "Pays-Bas",
        "PT" => "Portugal",
        "TN" => "Tunisie",
        "US" => "États-Unis",
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_agree_with_their_noun() {
        assert_eq!(counted(0, "album", "albums"), "0 album");
        assert_eq!(counted(1, "album", "albums"), "1 album");
        assert_eq!(counted(2, "album", "albums"), "2 albums");
    }
}
