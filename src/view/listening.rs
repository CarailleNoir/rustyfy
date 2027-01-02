use std::rc::Rc;
use std::time::Instant;

use slint::{ComponentHandle, Global, Image, Model, ModelRc, VecModel};

use super::View;
use super::artwork::Gallery;
use super::rows::{long_duration, thousands};
use crate::catalog::Query;
use crate::covers::{CoverKey, CoverSize};
use crate::host;
use crate::journal::{Rank, Summary};
use crate::ui::{Favourite, Figure, Listening};

const PERIODS: [Option<u64>; 3] = [Some(7), Some(30), None];
const RECENT: usize = 50;
const SONGS: usize = 0;
const ARTISTS: usize = 1;
const MILLISECONDS: u64 = 1000;

#[derive(Default)]
pub struct Favourites {
    rows: Rc<VecModel<Favourite>>,
    covers: Vec<Option<String>>,
}

impl Favourites {
    fn model(&self) -> ModelRc<Favourite> {
        ModelRc::from(Rc::clone(&self.rows))
    }

    fn uris(&self) -> impl Iterator<Item = String> {
        self.rows.iter().map(|row| row.uri.into())
    }

    fn replace(
        &mut self,
        entries: impl Iterator<Item = (Favourite, Option<String>)>,
        ranks: &[Rank],
    ) {
        let most = ranks.first().map_or(0, |rank| rank.count) as u64;
        let (rows, covers): (Vec<_>, Vec<_>) = entries
            .zip(ranks)
            .map(|((row, cover), rank)| {
                let share = share(rank.count as u64, most);
                (Favourite { share, ..row }, cover)
            })
            .unzip();
        self.covers = covers;
        self.rows.set_vec(rows);
    }

    fn change_cover(&mut self, row: usize, cover: String) {
        if let Some(known) = self.covers.get_mut(row)
            && known.as_ref() != Some(&cover)
        {
            *known = Some(cover);
            if let Some(mut shown) = self.rows.row_data(row) {
                shown.cover = Image::default();
                self.rows.set_row_data(row, shown);
            }
        }
    }

    fn unveil(&self, gallery: &mut Gallery) {
        for (row, cover) in self.covers.iter().enumerate() {
            if let Some(shown) = self.rows.row_data(row)
                && shown.cover.size().width == 0
            {
                let cover = gallery.image(cover.as_deref(), CoverSize::Row);
                if cover.size().width > 0 {
                    self.rows.set_row_data(row, Favourite { cover, ..shown });
                }
            }
        }
    }

    pub fn set_cover(&self, key: &CoverKey, image: &Image) {
        if key.size != CoverSize::Row {
            return;
        }
        for (row, cover) in self.covers.iter().enumerate() {
            if cover.as_ref() == Some(&key.url)
                && let Some(mut shown) = self.rows.row_data(row)
            {
                shown.cover = image.clone();
                self.rows.set_row_data(row, shown);
            }
        }
    }
}

impl View {
    pub(super) fn follow_listening(&mut self) {
        let finished = self.watch.follow(&self.playback, Instant::now());
        if let Some(listen) = finished.filter(|_| self.settings.journal) {
            self.journal.add(listen);
        }
    }

    pub fn take_leave(&mut self) {
        if let Some(listen) = self.watch.stop().filter(|_| self.settings.journal) {
            self.journal.add(listen);
        }
        self.remember_moment();
    }

    pub(super) fn show_listening(&mut self) {
        let window = self.window.clone_strong();
        let view = Listening::get(&window);
        let period = usize::try_from(view.get_period()).unwrap_or_default();
        let days = PERIODS.get(period).copied().flatten();
        let summary = self.journal.summary(days, host::clock_offset());
        view.set_figures(ModelRc::new(VecModel::from(figures(&summary))));
        let songs = summary.best_songs.iter().map(|rank| Favourite {
            uri: rank.listen.uri.as_str().into(),
            title: rank.listen.title.as_str().into(),
            detail: format!("{} • {}", rank.listen.artists.join(", "), times(rank.count)).into(),
            ..Favourite::default()
        });
        let covers = summary
            .best_songs
            .iter()
            .map(|rank| rank.listen.cover.clone());
        self.favourites[SONGS].replace(songs.zip(covers), &summary.best_songs);
        let artists = summary.best_artists.iter().map(|rank| Favourite {
            uri: rank.listen.artist_uri.clone().unwrap_or_default().into(),
            title: rank.listen.lead().into(),
            detail: format!(
                "{} • {}",
                times(rank.count),
                long_duration(rank.seconds * MILLISECONDS)
            )
            .into(),
            ..Favourite::default()
        });
        let covers = summary
            .best_artists
            .iter()
            .map(|rank| rank.listen.cover.clone());
        self.favourites[ARTISTS].replace(artists.zip(covers), &summary.best_artists);
        for favourites in &self.favourites {
            favourites.unveil(&mut self.gallery);
        }
        view.set_songs(self.favourites[SONGS].model());
        view.set_artists(self.favourites[ARTISTS].model());
        self.show_faces();
        let unknown: Vec<String> = self.favourites[ARTISTS]
            .uris()
            .filter(|uri| !uri.is_empty() && !self.known.entities.contains_key(uri))
            .collect();
        if !unknown.is_empty() {
            self.ask(Query::Glance(unknown));
        }
        let most = summary.hours.iter().copied().max().unwrap_or_default();
        let hours: VecModel<f32> = summary
            .hours
            .iter()
            .map(|seconds| share(*seconds, most))
            .collect();
        view.set_hours(ModelRc::new(hours));
        view.set_peak(peak(&summary).into());
        let recent = self.journal.recent(RECENT);
        self.ask(Query::Describe(
            recent.iter().map(|song| song.uri.clone()).collect(),
        ));
        self.listened.update(recent, &mut self.gallery);
        view.set_recent(self.listened.model());
    }

    pub(super) fn show_faces(&mut self) {
        let faces: Vec<(usize, String)> = self.favourites[ARTISTS]
            .uris()
            .enumerate()
            .filter_map(|(row, uri)| {
                let face = self.known.entities.get(&uri)?.image_url.clone()?;
                Some((row, face))
            })
            .collect();
        let artists = &mut self.favourites[ARTISTS];
        for (row, face) in faces {
            artists.change_cover(row, face);
        }
        artists.unveil(&mut self.gallery);
    }

    pub(super) fn erase_listening(&mut self) {
        let outcome = self.journal.erase();
        self.show_listening();
        match outcome {
            Ok(()) => self.notify("Historique effacé"),
            Err(error) => self.notify(&format!("Impossible d’effacer l’historique : {error}")),
        }
    }

    pub(super) fn open_listened(&mut self, uri: &str) {
        let song = self.journal.find(uri).map(crate::journal::Listen::song);
        if let Some(song) = song {
            self.play_alone(song);
        } else {
            self.open(uri);
        }
    }
}

fn figures(summary: &Summary) -> Vec<Figure> {
    let figure = |value: String, label: &str| Figure {
        value: value.into(),
        label: label.into(),
    };
    let daily = summary.seconds / summary.days.max(1) as u64;
    vec![
        figure(
            long_duration(summary.seconds * MILLISECONDS),
            "de musique écoutée",
        ),
        figure(
            long_duration(daily * MILLISECONDS),
            "par jour où tu écoutes",
        ),
        figure(thousands(summary.songs as u64), "titres différents"),
        figure(thousands(summary.artists as u64), "artistes différents"),
    ]
}

fn times(count: usize) -> String {
    format!("{count} écoute{}", if count > 1 { "s" } else { "" })
}

fn peak(summary: &Summary) -> String {
    let best = (0..summary.hours.len()).max_by_key(|&hour| summary.hours[hour]);
    best.filter(|_| summary.seconds > 0)
        .map(|hour| format!("Surtout entre {hour} h et {} h", (hour + 1) % 24))
        .unwrap_or_default()
}

fn share(part: u64, whole: u64) -> f32 {
    let narrow =
        |number: u64| f32::from(u16::try_from(number * 1000 / whole.max(1)).unwrap_or(1000));
    narrow(part) / 1000.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_best_hour_is_named() {
        let mut summary = Summary {
            seconds: 60,
            ..Summary::default()
        };
        summary.hours[23] = 60;
        assert_eq!(peak(&summary), "Surtout entre 23 h et 0 h");
        assert!(peak(&Summary::default()).is_empty());
        assert!((share(1, 2) - 0.5).abs() < 0.001);
        assert_eq!(times(1), "1 écoute");
    }
}
