use std::time::{Duration, SystemTime, UNIX_EPOCH};

use rustyfy_theme::Theme;
use slint::{Global, TimerMode};

use super::View;
use super::history::Place;
use crate::host;
use crate::ui::{ThemeShelf, Workshop as WorkshopView};
use crate::with_view;

const DAY: u64 = 86_400;
const HOUR: u64 = 3600;
const DUSK: u64 = 20;
const DAWN: u64 = 7;
const PACE: Duration = Duration::from_mins(1);

impl View {
    pub(super) fn worn(&self) -> &Theme {
        self.settings
            .night
            .as_ref()
            .filter(|_| is_night())
            .unwrap_or(&self.settings.theme)
    }

    pub(super) fn wear(&mut self, theme: Theme) {
        match &mut self.settings.night {
            Some(night) if is_night() => {
                *night = theme;
                self.notify("Thème de nuit changé");
            }
            _ => self.settings.theme = theme,
        }
        self.settings.save();
        self.follow_nights();
        self.change_clothes();
    }

    pub(super) fn choose_night(&mut self, from: ThemeShelf, index: i32) {
        let chosen = self.workshop.theme(from, index).cloned();
        self.settings.night = chosen.filter(|theme| self.settings.night.as_ref() != Some(theme));
        self.settings.save();
        self.follow_nights();
        self.change_clothes();
        let name = self
            .settings
            .night
            .as_ref()
            .map(|theme| theme.name.as_str());
        let message = name.map_or_else(
            || "Le même thème jour et nuit".to_owned(),
            |name| format!("« {name} » sera porté de {DUSK} h à {DAWN} h"),
        );
        self.notify(&message);
    }

    pub(super) fn forget_night(&mut self) {
        self.settings.night = None;
        self.settings.save();
        self.follow_nights();
        self.change_clothes();
    }

    pub(super) fn follow_nights(&mut self) {
        let name = self
            .settings
            .night
            .as_ref()
            .map(|theme| theme.name.as_str());
        let view = WorkshopView::get(&self.window);
        view.set_night(name.unwrap_or_default().into());
        view.set_day(self.settings.theme.name.as_str().into());
        if self.settings.night.is_none() {
            self.workshop.dusk.stop();
            return;
        }
        self.workshop.dusk.start(TimerMode::Repeated, PACE, || {
            with_view(|view| {
                if !view.is_trying() && !view.stage.wears(view.worn()) {
                    view.change_clothes();
                }
            });
        });
    }

    fn is_trying(&self) -> bool {
        self.workshop.draft.is_some()
            && (self.workshop.bench.is_open() || self.history.current() == &Place::Editor)
    }

    fn change_clothes(&mut self) {
        self.dress(&self.worn().clone());
        self.show_themes();
    }
}

fn is_night() -> bool {
    let clock = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs());
    is_dark(clock.saturating_add_signed(host::clock_offset()) % DAY / HOUR)
}

const fn is_dark(hour: u64) -> bool {
    hour >= DUSK || hour < DAWN
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_night_goes_past_midnight() {
        assert!(is_dark(20) && is_dark(0) && is_dark(6));
        assert!(!is_dark(7) && !is_dark(19));
    }
}
