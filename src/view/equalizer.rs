use std::fmt::Write;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::mpsc::Sender;

use rustyfy_sound::{Analyser, BANDS, Correction, Headphone, LARGEST_GAIN, Tuning, place_of};
use slint::{Global, Model, ModelRc, SharedString, VecModel};

use super::View;
use crate::background;
use crate::equalizer::{self, Equalizer};
use crate::host;
use crate::mixer::{Order, Report, Scope};
use crate::ui::{self, Band, HeadphoneState, SoundPreset};

const LABELS: [&str; BANDS.len()] = [
    "32", "64", "125", "250", "500", "1k", "2k", "4k", "8k", "16k",
];
const POINTS: usize = 160;
const EDGE: f32 = 24.0;
const LONGEST_NAME: usize = 24;

pub struct Mixing {
    orders: Sender<Order>,
    scope: Arc<Scope>,
    bands: Rc<VecModel<Band>>,
    analyser: Analyser,
    output: String,
    shelf: Vec<Headphone>,
    found: Vec<Headphone>,
}

impl Mixing {
    pub fn new(orders: Sender<Order>, scope: Arc<Scope>) -> Self {
        Self {
            orders,
            scope,
            bands: Rc::default(),
            analyser: Analyser::default(),
            output: String::new(),
            shelf: Vec::new(),
            found: Vec::new(),
        }
    }

    fn play(&self, tuning: Option<Tuning>) {
        let _ = self.orders.send(Order::Tune(tuning.map(Box::new)));
    }
}

impl View {
    fn tuning(&self) -> &Tuning {
        self.settings.equalizer.current(&self.mixing.output)
    }

    pub(super) fn prepare_equalizer(&mut self) {
        let view = ui::Equalizer::get(&self.window);
        view.set_available(host::EQUALIZER);
        view.set_reach(number(LARGEST_GAIN));
        let bands = BANDS.iter().zip(LABELS).map(|(&frequency, label)| Band {
            label: label.into(),
            place: number(place_of(frequency)),
            gain: 0.0,
        });
        self.mixing.bands.set_vec(bands.collect::<Vec<_>>());
        view.set_bands(ModelRc::from(Rc::clone(&self.mixing.bands)));
        self.show_presets();
        self.show_sound();
        self.apply_sound();
    }

    pub(super) fn open_equalizer(&mut self) {
        self.mixing.scope.watch(true);
        self.show_sound();
    }

    pub(super) fn leave_equalizer(&mut self) {
        self.mixing.scope.watch(false);
        self.mixing.shelf = Vec::new();
        self.mixing.found = Vec::new();
        let view = ui::Equalizer::get(&self.window);
        view.set_words(SharedString::default());
        view.set_search(HeadphoneState::Idle);
        view.set_spectrum(SharedString::default());
        self.show_found();
    }

    fn apply_sound(&self) {
        let equalizer = &self.settings.equalizer;
        self.mixing
            .play(equalizer.on.then(|| self.tuning().clone()));
    }

    fn change_sound(&mut self, change: impl FnOnce(&mut Equalizer, &str)) {
        change(&mut self.settings.equalizer, &self.mixing.output);
        self.show_sound();
        self.apply_sound();
    }

    fn settle(&mut self, change: impl FnOnce(&mut Equalizer, &str)) {
        self.change_sound(change);
        self.settings.save();
    }

    pub(super) fn settle_sound(&mut self) {
        self.settings.save();
    }

    pub(super) fn switch_equalizer(&mut self) {
        ui::Equalizer::get(&self.window).set_refused(false);
        self.settle(|equalizer, _| equalizer.on = !equalizer.on);
    }

    pub(super) fn set_band(&mut self, band: usize, gain: f32) {
        self.change_sound(|equalizer, output| {
            equalizer.on = true;
            if let Some(slot) = equalizer.current_mut(output).bands.get_mut(band) {
                *slot = f64::from(gain);
            }
        });
    }

    pub(super) fn choose_sound(&mut self, preset: usize) {
        self.settle(|equalizer, output| {
            let chosen = equalizer.presets().nth(preset).map(|(_, _, bands)| *bands);
            if let Some(bands) = chosen {
                equalizer.on = true;
                equalizer.current_mut(output).bands = bands;
            }
        });
    }

    pub(super) fn keep_sound(&mut self, name: &str) {
        let name: String = name.trim().chars().take(LONGEST_NAME).collect();
        if name.is_empty() {
            return;
        }
        let bands = self.tuning().bands;
        self.settle(|equalizer, _| equalizer.keep(&name, bands));
        self.show_presets();
        self.show_sound();
        self.notify(&format!("« {name} » est gardé"));
    }

    pub(super) fn drop_sound(&mut self, preset: usize) {
        if let Some(dropped) = self.settings.equalizer.drop_own(preset) {
            self.settings.save();
            self.show_presets();
            self.show_sound();
            self.notify(&format!("« {} » est supprimé", dropped.name));
        }
    }

    pub(super) fn toggle_steady(&mut self) {
        self.settle(|equalizer, output| {
            let tuning = equalizer.current_mut(output);
            tuning.louder = !tuning.louder;
        });
    }

    pub(super) fn toggle_by_output(&mut self) {
        self.settle(|equalizer, _| equalizer.by_output = !equalizer.by_output);
    }

    pub(super) fn compare_sound(&mut self, original: bool) {
        if original && self.settings.equalizer.on {
            self.mixing.play(Some(Tuning::default()));
        } else {
            self.apply_sound();
        }
    }

    pub(super) fn hear_report(&mut self, report: Report) {
        let view = ui::Equalizer::get(&self.window);
        match report {
            Report::Output(name) => {
                view.set_output(name.as_str().into());
                self.mixing.output = name;
                if self.settings.equalizer.by_output {
                    self.show_sound();
                    self.apply_sound();
                }
            }
            Report::Refused => {
                view.set_refused(true);
                self.settle(|equalizer, _| equalizer.on = false);
                self.notify("L’égaliseur n’a pas pu démarrer, le son reste normal");
            }
        }
    }

    fn show_presets(&self) {
        let own = rustyfy_sound::PRESETS.len();
        let presets: VecModel<SoundPreset> = self
            .settings
            .equalizer
            .presets()
            .enumerate()
            .map(|(place, (name, about, _))| SoundPreset {
                name: name.into(),
                about: about.into(),
                own: place >= own,
            })
            .collect();
        ui::Equalizer::get(&self.window).set_presets(ModelRc::new(presets));
    }

    fn show_sound(&self) {
        let view = ui::Equalizer::get(&self.window);
        let equalizer = &self.settings.equalizer;
        let tuning = self.tuning();
        for (row, gain) in tuning.bands.iter().enumerate() {
            if let Some(band) = self.mixing.bands.row_data(row) {
                let gain = number(*gain);
                self.mixing.bands.set_row_data(row, Band { gain, ..band });
            }
        }
        let chosen = equalizer.preset_of(&tuning.bands);
        view.set_chosen(
            chosen
                .and_then(|place| i32::try_from(place).ok())
                .unwrap_or(-1),
        );
        view.set_on(equalizer.on);
        view.set_steady(!tuning.louder);
        view.set_by_output(equalizer.by_output);
        let correction = tuning.correction.as_ref();
        view.set_correction(
            correction
                .map(|correction| correction.name.as_str().into())
                .unwrap_or_default(),
        );
        let level = format!("{:+.1} dB", tuning.level())
            .replace('.', ",")
            .replace('-', "−");
        view.set_level(level.into());
        self.draw_sound();
    }

    pub(super) fn draw_sound(&self) {
        let view = ui::Equalizer::get(&self.window);
        let (width, height) = (view.get_width(), view.get_height());
        if width <= 0.0 || height <= 0.0 {
            return;
        }
        let middle = height / 2.0;
        let decibel = (middle - EDGE) / number(LARGEST_GAIN);
        let heights = self
            .tuning()
            .curve(POINTS)
            .into_iter()
            .map(|gain| (middle - number(gain) * decibel).clamp(2.0, height - 2.0));
        let line = trace(heights, POINTS, width);
        view.set_relief(format!("{line}L{width:.1} {middle:.1}L0 {middle:.1}Z").into());
        view.set_curve(line.into());
    }

    pub(super) fn look_at_sound(&mut self) {
        let view = ui::Equalizer::get(&self.window);
        let (width, height) = (view.get_width(), view.get_height());
        let (sound, rate) = self.mixing.scope.read();
        let columns = self.mixing.analyser.look(&sound, rate);
        view.set_moving(!self.mixing.analyser.is_still());
        let heights = columns
            .iter()
            .map(|column| height - column * (height - EDGE));
        let line = trace(heights, columns.len(), width);
        view.set_spectrum(format!("{line}L{width:.1} {height:.1}L0 {height:.1}Z").into());
    }

    pub(super) fn search_headphones(&mut self, text: &str) {
        let view = ui::Equalizer::get(&self.window);
        if self.mixing.shelf.is_empty() {
            if !text.trim().is_empty() && view.get_search() != HeadphoneState::Loading {
                view.set_search(HeadphoneState::Loading);
                background(equalizer::headphones, View::receive_headphones);
            }
            return;
        }
        self.mixing.found = equalizer::find(&self.mixing.shelf, text);
        self.show_found();
    }

    fn receive_headphones(&mut self, list: Option<Vec<Headphone>>) {
        let view = ui::Equalizer::get(&self.window);
        if view.get_search() != HeadphoneState::Loading {
            return;
        }
        if let Some(list) = list {
            self.mixing.shelf = list;
            view.set_search(HeadphoneState::Ready);
            let words = view.get_words();
            self.search_headphones(&words);
        } else {
            view.set_search(HeadphoneState::Failed);
        }
    }

    fn show_found(&self) {
        let found: VecModel<ui::Headphone> = self
            .mixing
            .found
            .iter()
            .map(|headphone| ui::Headphone {
                name: headphone.name.as_str().into(),
                source: headphone.source.as_str().into(),
            })
            .collect();
        ui::Equalizer::get(&self.window).set_found(ModelRc::new(found));
    }

    pub(super) fn choose_headphone(&mut self, place: usize) {
        if let Some(headphone) = self.mixing.found.get(place).cloned() {
            background(
                move || equalizer::correction(&headphone),
                View::receive_correction,
            );
        }
    }

    fn receive_correction(&mut self, correction: Option<Correction>) {
        let Some(correction) = correction else {
            self.notify("Cette correction n’a pas pu être chargée");
            return;
        };
        let view = ui::Equalizer::get(&self.window);
        view.set_words(SharedString::default());
        self.mixing.found.clear();
        self.show_found();
        self.notify(&format!("Correction appliquée : {}", correction.name));
        self.settle(|equalizer, output| {
            equalizer.on = true;
            equalizer.current_mut(output).correction = Some(correction);
        });
    }

    pub(super) fn forget_headphone(&mut self) {
        self.settle(|equalizer, output| equalizer.current_mut(output).correction = None);
    }
}

fn trace(heights: impl Iterator<Item = f32>, points: usize, width: f32) -> String {
    let last = u16::try_from(points.max(2) - 1).map_or(1.0, f32::from);
    let mut line = String::with_capacity(points * 12);
    for (place, height) in (0_u16..).zip(heights) {
        let step = if place == 0 { 'M' } else { 'L' };
        let across = width * f32::from(place) / last;
        let _ = write!(line, "{step}{across:.1} {height:.1}");
    }
    line
}

#[allow(clippy::cast_possible_truncation)]
fn number(value: f64) -> f32 {
    value as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_goes_from_edge_to_edge() {
        let line = trace([1.0, 2.0, 3.0].into_iter(), 3, 100.0);
        assert_eq!(line, "M0.0 1.0L50.0 2.0L100.0 3.0");
    }
}
