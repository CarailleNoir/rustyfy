use std::time::Instant;

use slint::{ComponentHandle, Global, ModelRc, VecModel};

use super::View;
use super::rows::{long_duration, thousands};
use crate::catalog::Query;
use crate::covers::CoverSize;
use crate::host;
use crate::journal::{Rank, Summary};
use crate::ui::{Favourite, Figure, Listening};

const PERIODS: [Option<u64>; 3] = [Some(7), Some(30), None];
const RECENT: usize = 50;
const MILLISECONDS: u64 = 1000;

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
        view.set_songs(self.favourites(&summary.best_songs, |rank| {
            (
                rank.listen.uri.clone(),
                rank.listen.title.clone(),
                format!("{} • {}", rank.listen.artists.join(", "), times(rank.count)),
            )
        }));
        view.set_artists(self.favourites(&summary.best_artists, |rank| {
            (
                rank.listen.artist_uri.clone().unwrap_or_default(),
                rank.listen.lead().to_owned(),
                format!(
                    "{} • {}",
                    times(rank.count),
                    long_duration(rank.seconds * MILLISECONDS)
                ),
            )
        }));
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

    fn favourites(
        &mut self,
        ranks: &[Rank],
        describe: impl Fn(&Rank) -> (String, String, String),
    ) -> ModelRc<Favourite> {
        let most = ranks.first().map_or(0, |rank| rank.count);
        let rows: VecModel<Favourite> = ranks
            .iter()
            .map(|rank| {
                let (uri, title, detail) = describe(rank);
                let cover = rank.listen.cover.as_deref();
                Favourite {
                    uri: uri.into(),
                    title: title.into(),
                    detail: detail.into(),
                    share: share(rank.count as u64, most as u64),
                    cover: self.gallery.image(cover, CoverSize::Row),
                }
            })
            .collect();
        ModelRc::new(rows)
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
