use std::rc::Rc;

use slint::{Global, ModelRc, SharedString, VecModel};

use super::View;
use super::history::Place;
use crate::catalog::ShelfSlot;
use crate::covers::CoverSize;
use crate::host;
use crate::player::Command;
use crate::spotify::{ItemKind, User};
use crate::ui::{Account, Library, Preferences, Queue, Session, ShelfRow, SidePanel};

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
        view.set_startup_available(cfg!(windows));
        view.set_at_startup(host::starts_with_session());
        view.set_version(VERSION.into());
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
        self.known.entities.clear();
        self.known.avatar = None;
        self.shelves.clear();
        self.page = None;
        self.show_library();
        self.show_account();
        Session::get(&self.window).set_avatar(slint::Image::default());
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
