use std::collections::HashMap;

use slint::{Global, Model, ModelRc, VecModel};

use super::View;
use crate::catalog::Query;
use crate::host;
use crate::spotify::Song;
use crate::ui::{Dialog, DialogKind, Twin};
use crate::words::fold;

const TOLERANCE_MS: u64 = 2000;

struct Copy {
    position: usize,
    certain: bool,
}

impl View {
    pub(super) fn find_twins(&mut self, playlist: &str) {
        let open = self.page.as_ref();
        if !open.is_some_and(|open| open.complete && open.page.entity.uri == playlist) {
            self.open(playlist);
            self.hunted = Some(playlist.to_owned());
            self.notify("Je cherche les doublons…");
            return;
        }
        self.hunted = None;
        let list = &self.page_songs.list;
        let copies = copies(list);
        if copies.is_empty() {
            self.notify("Aucun doublon dans cette playlist");
            return;
        }
        let rows: VecModel<Twin> = copies
            .iter()
            .map(|copy| Twin {
                title: list[copy.position].name.as_str().into(),
                detail: format!(
                    "{} • n° {}{}",
                    list[copy.position].artists.join(", "),
                    copy.position + 1,
                    if copy.certain {
                        ""
                    } else {
                        " • autre version"
                    }
                )
                .into(),
                certain: copy.certain,
                chosen: copy.certain,
            })
            .collect();
        self.twins = copies
            .iter()
            .map(|copy| (copy.position, list[copy.position].uri.clone()))
            .collect();
        let dialog = Dialog::get(&self.window);
        dialog.set_uri(playlist.into());
        dialog.set_twins(ModelRc::new(rows));
        self.count_twins();
        self.behind_glass(|window| Dialog::get(window).set_kind(DialogKind::Duplicates));
    }

    pub(super) fn toggle_twin(&mut self, index: i32) {
        let twins = Dialog::get(&self.window).get_twins();
        if let Ok(index) = usize::try_from(index)
            && let Some(twin) = twins.row_data(index)
        {
            twins.set_row_data(
                index,
                Twin {
                    chosen: !twin.chosen,
                    ..twin
                },
            );
            self.count_twins();
        }
    }

    fn count_twins(&self) {
        let dialog = Dialog::get(&self.window);
        let chosen = dialog.get_twins().iter().filter(|twin| twin.chosen).count();
        dialog.set_doomed(i32::try_from(chosen).unwrap_or(i32::MAX));
    }

    pub(super) fn remove_twins(&mut self) {
        let dialog = Dialog::get(&self.window);
        let chosen = dialog.get_twins();
        let songs: Vec<_> = std::mem::take(&mut self.twins)
            .into_iter()
            .zip(chosen.iter())
            .filter(|(_, twin)| twin.chosen)
            .map(|(song, _)| song)
            .collect();
        dialog.set_kind(DialogKind::Closed);
        if !songs.is_empty() {
            self.ask(Query::RemoveFromPlaylist {
                playlist: dialog.get_uri().into(),
                songs,
            });
        }
    }

    pub(super) fn copy_titles(&mut self) {
        let lines: Vec<String> = self
            .page_songs
            .visible()
            .map(|song| format!("{} - {}", song.artists.join(", "), song.name))
            .collect();
        let copied = !lines.is_empty() && host::copy(&lines.join("\n"));
        self.notify(&if copied {
            format!("{} titres copiés", lines.len())
        } else {
            "Rien à copier".to_owned()
        });
    }
}

fn copies(songs: &[Song]) -> Vec<Copy> {
    let mut exact: HashMap<&str, usize> = HashMap::new();
    let mut close: HashMap<(String, String), Vec<u64>> = HashMap::new();
    let mut copies = Vec::new();
    for (position, song) in songs.iter().enumerate() {
        let length = song.details.as_ref().map(|details| details.duration_ms);
        let artist = song.artists.first().map(|name| fold(name));
        let key = (fold(&song.name), artist.unwrap_or_default());
        let certain = exact.insert(&song.uri, position).is_some();
        let lengths = close.entry(key).or_default();
        let alike = length.is_some_and(|length| {
            lengths
                .iter()
                .any(|known| known.abs_diff(length) <= TOLERANCE_MS)
        });
        lengths.extend(length);
        if certain || alike {
            copies.push(Copy { position, certain });
        }
    }
    copies
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::spotify::SongDetails;

    #[test]
    fn copies_and_other_versions_are_told_apart() {
        let song = |uri: &str, name: &str, duration_ms: u64| Song {
            uri: uri.to_owned(),
            name: name.to_owned(),
            artists: vec!["Nova".to_owned()],
            details: Some(SongDetails {
                duration_ms,
                ..SongDetails::default()
            }),
            ..Song::default()
        };
        let songs = [
            song("a", "Été", 200_000),
            song("b", "ete", 201_000),
            song("c", "Été", 260_000),
            song("a", "Été", 200_000),
        ];
        let found: Vec<_> = copies(&songs)
            .iter()
            .map(|copy| (copy.position, copy.certain))
            .collect();
        assert_eq!(found, [(1, false), (3, true)]);
    }
}
