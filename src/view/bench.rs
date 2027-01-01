use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use rustyfy_theme::code::{self, Hand};
use rustyfy_theme::reference;
use slint::{Global, Timer, TimerMode};

use super::View;
use super::history::Place;
use crate::host;
use crate::safe;
use crate::themes;
use crate::ui::Workshop as WorkshopView;
use crate::with_view;

const SCHEMA: &str = "theme.schema.json";
const LINK: &str = "$schema";
const PACE: Duration = Duration::from_millis(350);

#[derive(Default)]
pub struct Bench {
    file: Option<PathBuf>,
    read: String,
    touched: Option<SystemTime>,
    watch: Timer,
}

impl Bench {
    pub fn is_open(&self) -> bool {
        self.file.is_some()
    }
}

impl View {
    pub(super) fn open_bench(&mut self) {
        let known = self.workshop.bench.file.as_ref();
        if let Some(file) = known.filter(|file| file.is_file()) {
            if !host::open(file) {
                self.notify("Aucun programme ne veut ouvrir ce fichier");
            }
            return;
        }
        let (Some(store), Some(draft)) = (&self.store, &self.workshop.draft) else {
            return;
        };
        let folder = store.bench();
        let file = folder.join(themes::file_name(&draft.theme));
        let text = linked(&draft.hand.text);
        if fs::read_to_string(&file).is_ok_and(|known| known != text) {
            safe::set_aside(&file);
        }
        let schema = serde_json::to_string_pretty(&reference::schema()).unwrap_or_default();
        let ready = fs::create_dir_all(&folder)
            .and_then(|()| fs::write(folder.join(SCHEMA), schema))
            .and_then(|()| fs::write(&file, &text));
        if let Err(error) = ready {
            self.notify(&format!("Impossible d’écrire le fichier : {error}"));
            return;
        }
        if !host::open(&file) {
            self.notify("Aucun programme ne veut ouvrir ce fichier");
        }
        let bench = &mut self.workshop.bench;
        bench.read.clone_from(&text);
        bench.watch.start(TimerMode::Repeated, PACE, || {
            with_view(View::read_bench);
        });
        WorkshopView::get(&self.window).set_file(file.display().to_string().into());
        bench.file = Some(file);
        self.receive(text);
    }

    fn read_bench(&mut self) {
        let bench = &mut self.workshop.bench;
        let touched = bench.file.as_ref().and_then(|file| moment(file));
        if touched.is_some() && touched == bench.touched {
            return;
        }
        bench.touched = touched;
        let text = bench
            .file
            .as_ref()
            .and_then(|file| fs::read_to_string(file).ok());
        let Some(text) = text else {
            return;
        };
        let text = text.trim_start_matches('\u{feff}').replace("\r\n", "\n");
        if text == bench.read || text.trim().is_empty() {
            return;
        }
        bench.read.clone_from(&text);
        self.receive(text);
        let fault = self.workshop.draft.as_ref().and_then(|draft| {
            let fault = draft.faults.iter().find(|fault| fault.grave)?;
            let (line, _) = code::position(&draft.hand.text, fault.span.start);
            Some(format!("Ligne {} : {}", line + 1, fault.message))
        });
        if let Some(fault) = fault.filter(|_| self.history.current() != &Place::Editor) {
            self.notify(&fault);
        }
    }

    fn receive(&mut self, text: String) {
        let Some(draft) = &mut self.workshop.draft else {
            return;
        };
        if text == draft.hand.text {
            return;
        }
        let caret = draft.hand.caret;
        draft.change(Hand::new(text, caret), false);
        self.push_script();
        self.follow_text();
    }

    pub(super) fn follow_draft(&mut self) {
        let (bench, Some(draft)) = (&mut self.workshop.bench, &self.workshop.draft) else {
            return;
        };
        let Some(file) = &bench.file else {
            return;
        };
        let text = &draft.hand.text;
        if *text == bench.read {
            return;
        }
        let untouched = fs::read_to_string(file).is_ok_and(|known| {
            known.trim_start_matches('\u{feff}').replace("\r\n", "\n") == bench.read
        });
        if untouched && fs::write(file, text).is_ok() {
            bench.read.clone_from(text);
            bench.touched = moment(file);
        }
    }

    pub(super) fn close_bench(&mut self) {
        if !self.workshop.bench.is_open() {
            return;
        }
        self.workshop.bench = Bench::default();
        WorkshopView::get(&self.window).set_file("".into());
        let unlinked = self
            .workshop
            .draft
            .as_ref()
            .map(|draft| code::change(&draft.hand.text, &[LINK], None));
        if let Some(text) = unlinked {
            self.receive(text);
        }
    }
}

fn linked(text: &str) -> String {
    if code::tree(text).at(&[LINK]).is_some() {
        return text.to_owned();
    }
    let link = format!("{{\n  \"{LINK}\": \"./{SCHEMA}\",");
    text.replacen('{', &link, 1)
}

fn moment(file: &Path) -> Option<SystemTime> {
    fs::metadata(file).ok()?.modified().ok()
}
