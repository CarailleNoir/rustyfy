use slint::{Global, Image};

use super::View;
use crate::background;
use crate::catalog::Query;
use crate::covers::{Artwork, CoverSize, Pixels};
use crate::host;
use crate::pictures;
use crate::player::Command;
use crate::spotify::{Entity, ItemKind, PlaylistChange, PlaylistSheet, is_liked_songs, web_link};
use crate::ui::{Dialog, DialogKind, EntryKind, Menu, MenuEntry, MenuKind, SongSource};

const NEW_PLAYLIST: &str = "Ma playlist";

#[derive(Default)]
pub struct Editing {
    sheet: PlaylistSheet,
    picture: Option<Pixels>,
}

#[derive(Default)]
pub struct Retouch {
    name: Option<String>,
    description: Option<String>,
    cover: Option<String>,
}

impl Retouch {
    pub fn settle(&mut self, entity: &mut Entity) {
        self.name.take_if(|name| *name == entity.name);
        self.description
            .take_if(|description| *description == entity.description);
        self.apply(entity);
    }

    fn apply(&self, entity: &mut Entity) {
        if let Some(name) = &self.name {
            entity.name.clone_from(name);
        }
        if let Some(description) = &self.description {
            entity.description.clone_from(description);
        }
        if self.cover.is_some() {
            entity.image_url.clone_from(&self.cover);
        }
    }
}

impl View {
    pub(super) fn open_entry_menu(&mut self, uri: &str, left: f32, top: f32) {
        let menu = Menu::get(&self.window);
        let kind = match ItemKind::of(uri) {
            _ if is_liked_songs(uri) => EntryKind::Liked,
            ItemKind::Playlist => EntryKind::Playlist,
            ItemKind::Album => EntryKind::Album,
            ItemKind::Artist => EntryKind::Artist,
            ItemKind::Show => EntryKind::Show,
            ItemKind::Track | ItemKind::Other => return,
        };
        let title = self.glimpse(uri).map(|entity| entity.name);
        menu.set_entry(MenuEntry {
            uri: uri.into(),
            title: title.unwrap_or_default().into(),
            kind,
            owned: kind == EntryKind::Playlist && self.owns(uri),
            saved: self.has_in_library(uri),
        });
        menu.set_x(left);
        menu.set_y(top);
        self.behind_glass(|window| Menu::get(window).set_kind(MenuKind::Entry));
    }

    fn has_in_library(&self, uri: &str) -> bool {
        let shown = self
            .page
            .as_ref()
            .filter(|open| open.complete && open.page.entity.uri == uri);
        shown.map_or_else(
            || self.library.iter().any(|item| item.uri == uri),
            |open| open.page.saved,
        )
    }

    pub(super) fn owns(&self, uri: &str) -> bool {
        let shown = self
            .page
            .as_ref()
            .map(|open| &open.page.entity)
            .filter(|entity| entity.uri == uri);
        self.known
            .entities
            .get(uri)
            .or(shown)
            .is_some_and(|entity| self.is_mine(entity))
    }

    pub(super) fn is_mine(&self, entity: &Entity) -> bool {
        let me = self.user.uri();
        !self.user.username.is_empty()
            && ItemKind::of(&entity.uri) == ItemKind::Playlist
            && !is_liked_songs(&entity.uri)
            && entity.contributors.iter().any(|owner| owner.uri == me)
    }

    pub(super) fn create_playlist(&mut self, content: Vec<String>) {
        let names = self.library.iter().map(|item| item.name.as_str());
        self.ask(Query::CreatePlaylist {
            name: next_name(names),
            content,
        });
    }

    pub(super) fn copy_link(&mut self, uri: &str) {
        let copied = web_link(uri).is_some_and(|link| host::copy(&link));
        self.notify(if copied {
            "Lien copié"
        } else {
            "Impossible de copier le lien"
        });
    }

    pub(super) fn ask_deletion(&mut self, uri: &str) {
        let dialog = Dialog::get(&self.window);
        let name = self.glimpse(uri).map(|entity| entity.name);
        dialog.set_uri(uri.into());
        dialog.set_name(name.unwrap_or_default().into());
        self.behind_glass(|window| Dialog::get(window).set_kind(DialogKind::Delete));
    }

    pub(super) fn edit_playlist(&mut self, uri: &str) {
        self.ask(Query::Inspect(uri.to_owned()));
    }

    pub(super) fn show_editing(&mut self, uri: &str, sheet: PlaylistSheet) {
        let dialog = Dialog::get(&self.window);
        let cover = self.glimpse(uri).and_then(|entity| entity.image_url);
        dialog.set_uri(uri.into());
        dialog.set_name(sheet.name.as_str().into());
        dialog.set_description(sheet.description.as_str().into());
        dialog.set_public(sheet.public);
        dialog.set_picture(self.gallery.image(cover.as_deref(), CoverSize::Large));
        dialog.set_pictures_available(self.store.is_some());
        self.editing = Editing {
            sheet,
            picture: None,
        };
        self.behind_glass(|window| Dialog::get(window).set_kind(DialogKind::Edit));
    }

    pub(super) fn choose_picture(&mut self) {
        let Some(store) = self.store.clone() else {
            return;
        };
        let handle = self.handle;
        background(
            move || {
                let source = host::pick_picture(handle)?;
                Some(pictures::keep_cover(&source, &store.picture()))
            },
            |view, chosen| match chosen {
                Some(Some(pixels)) => {
                    let picture = Image::from_rgba8(pixels.clone());
                    Dialog::get(&view.window).set_picture(picture);
                    view.editing.picture = Some(pixels);
                }
                Some(None) => view.notify("Cette image est illisible"),
                None => {}
            },
        );
    }

    pub(super) fn save_playlist(&mut self) {
        let dialog = Dialog::get(&self.window);
        let written = PlaylistSheet {
            name: dialog.get_name().trim().to_owned(),
            description: dialog.get_description().trim().to_owned(),
            public: dialog.get_public(),
        };
        if written.name.is_empty() {
            self.notify("Il faut un nom");
            return;
        }
        dialog.set_kind(DialogKind::Closed);
        let mut change = difference(&self.editing.sheet, written);
        if self.editing.picture.is_some() {
            change.picture = self.store.as_ref().map(crate::host::Store::picture);
        }
        if change != PlaylistChange::default() {
            self.ask(Query::Update {
                playlist: dialog.get_uri().into(),
                change,
            });
        }
    }

    pub(super) fn retouch(&mut self, playlist: String, change: PlaylistChange) {
        let picture = change.picture.and_then(|_| self.editing.picture.take());
        let cover = picture.map(|pixels| self.gallery.choose(&playlist, Artwork::of(pixels)));
        let retouch = self.known.retouches.entry(playlist.clone()).or_default();
        retouch.name = change.name.or(retouch.name.take());
        retouch.description = change.description.or(retouch.description.take());
        retouch.cover = cover.or(retouch.cover.take());
        if let Some(entity) = self.known.entities.get_mut(&playlist) {
            retouch.apply(entity);
        }
        let open = self.page.as_mut().map(|open| &mut open.page.entity);
        if let Some(entity) = open.filter(|entity| entity.uri == playlist) {
            retouch.apply(entity);
            self.show_header();
        }
        self.show_library();
    }

    pub(super) fn move_song(&mut self, source: SongSource, from: usize, to: usize, uri: &str) {
        let uri = uri.to_owned();
        if from == to {
            return;
        }
        match source {
            SongSource::Queue => {
                self.queue.shift(from, to, &mut self.gallery);
                self.order(Command::Rearrange { from, to, uri });
            }
            SongSource::Page => {
                let Some(playlist) = self.page.as_ref().map(|open| open.page.entity.uri.clone())
                else {
                    return;
                };
                let known = self.page_songs.list.get(from);
                if known.is_none_or(|song| song.uri != uri) || !self.owns(&playlist) {
                    self.notify("La playlist a changé entre-temps, réessaie");
                    return;
                }
                self.page_songs.shift(from, to, &mut self.gallery);
                self.count_picks();
                self.ask(Query::Move {
                    playlist,
                    song: uri,
                    from,
                    to,
                });
            }
            SongSource::Search | SongSource::History => {}
        }
    }

    pub(super) fn remove_song(&mut self, row: usize, uri: &str) {
        let position = self.page_songs.origin(row).unwrap_or(row);
        let (Some(open), Some(song)) = (&self.page, self.page_songs.list.get(position)) else {
            return;
        };
        if song.uri != uri || !self.owns(&open.page.entity.uri) {
            self.notify("La playlist a changé entre-temps, réessaie");
            return;
        }
        self.ask(Query::RemoveFromPlaylist {
            playlist: open.page.entity.uri.clone(),
            songs: vec![(position, song.uri.clone())],
        });
    }
}

fn next_name<'a>(names: impl Iterator<Item = &'a str>) -> String {
    let taken = names.filter(|name| name.starts_with(NEW_PLAYLIST)).count();
    format!("{NEW_PLAYLIST} n° {}", taken + 1)
}

fn difference(before: &PlaylistSheet, after: PlaylistSheet) -> PlaylistChange {
    PlaylistChange {
        name: (before.name != after.name).then_some(after.name),
        description: (before.description != after.description).then_some(after.description),
        public: (before.public != after.public).then_some(after.public),
        picture: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_playlists_are_numbered() {
        assert_eq!(next_name(["Rap"].into_iter()), "Ma playlist n° 1");
        assert_eq!(
            next_name(["Ma playlist", "Rap", "Ma playlist n° 2"].into_iter()),
            "Ma playlist n° 3"
        );
    }

    #[test]
    fn only_what_changed_is_sent() {
        let before = PlaylistSheet {
            name: "A".to_owned(),
            description: String::new(),
            public: true,
        };
        let after = PlaylistSheet {
            name: "B".to_owned(),
            ..before.clone()
        };
        let change = difference(&before, after);
        assert_eq!(change.name.as_deref(), Some("B"));
        assert_eq!((change.description, change.public), (None, None));
        assert_eq!(
            difference(&before, before.clone()),
            PlaylistChange::default()
        );
    }
}
