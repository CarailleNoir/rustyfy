use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use rustyfy_theme::{Theme, reference};
use slint::{Global, ModelRc, Timer, TimerMode, VecModel};

use super::View;
use super::history::Place;
use crate::host;
use crate::safe;
use crate::themes;
use crate::ui::{Chapter, Example, Guide, Setting, Workshop as WorkshopView};
use crate::with_view;

const SCHEMA: &str = "theme.schema.json";
const PACE: Duration = Duration::from_millis(350);

#[derive(Default)]
pub struct Bench {
    file: Option<PathBuf>,
    read: String,
    broken: bool,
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
        if let Some(file) = self
            .workshop
            .bench
            .file
            .as_ref()
            .filter(|file| file.is_file())
        {
            if !host::open(file) {
                self.notify("Aucun programme ne veut ouvrir ce fichier");
            }
            return;
        }
        let (Some(store), Some(draft)) = (&self.store, &self.workshop.draft) else {
            return;
        };
        let folder = store.bench();
        let file = folder.join(themes::file_name(draft));
        let text = draft.to_file(&format!("./{SCHEMA}"));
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
        bench.read = text;
        bench.broken = false;
        bench.watch.start(TimerMode::Repeated, PACE, || {
            with_view(View::read_bench);
        });
        WorkshopView::get(&self.window).set_file(file.display().to_string().into());
        bench.file = Some(file);
        self.report_bench("");
    }

    fn read_bench(&mut self) {
        let bench = &mut self.workshop.bench;
        let touched = bench.file.as_ref().and_then(|file| moment(file));
        if touched.is_some() && touched == bench.touched {
            return;
        }
        bench.touched = touched;
        let Some(text) = bench
            .file
            .as_ref()
            .and_then(|file| fs::read_to_string(file).ok())
        else {
            return;
        };
        let text = text.trim_start_matches('\u{feff}').to_owned();
        if text == bench.read || text.trim().is_empty() {
            return;
        }
        let parsed = Theme::parse(&text);
        bench.read = text;
        bench.broken = parsed.is_err();
        match parsed {
            Ok(theme) => {
                self.report_bench("");
                self.workshop.draft = Some(theme);
                self.refresh_editor();
            }
            Err(error) => {
                let error = error.to_string();
                self.report_bench(&error);
                if self.history.current() != &Place::Editor {
                    self.notify(&error);
                }
            }
        }
    }

    fn report_bench(&self, fault: &str) {
        WorkshopView::get(&self.window).set_fault(fault.into());
    }

    pub(super) fn follow_draft(&mut self) {
        let (bench, Some(draft)) = (&mut self.workshop.bench, &self.workshop.draft) else {
            return;
        };
        let Some(file) = bench.file.as_ref().filter(|_| !bench.broken) else {
            return;
        };
        if Theme::parse(&bench.read).is_ok_and(|known| known == *draft) {
            return;
        }
        let untouched = fs::read_to_string(file)
            .is_ok_and(|text| text.trim_start_matches('\u{feff}') == bench.read);
        if !untouched {
            return;
        }
        let text = draft.to_file(&format!("./{SCHEMA}"));
        if fs::write(file, &text).is_ok() {
            bench.read = text;
        }
    }

    pub(super) fn close_bench(&mut self) {
        self.workshop.bench = Bench::default();
        let view = WorkshopView::get(&self.window);
        view.set_file("".into());
        view.set_fault("".into());
    }

    pub(super) fn open_guide(&mut self) {
        let guide = Guide::get(&self.window);
        let chapters: VecModel<Chapter> = reference::CHAPTERS.iter().map(chapter).collect();
        let examples: VecModel<Example> = rustyfy_theme::guide::examples()
            .into_iter()
            .map(|example| Example {
                title: example.title.into(),
                code: example.code.trim().into(),
            })
            .collect();
        guide.set_chapters(ModelRc::new(chapters));
        guide.set_examples(ModelRc::new(examples));
        self.go(Place::Guide);
    }

    pub(super) fn copy_guide(&mut self) {
        let copied = host::copy(&rustyfy_theme::guide::page());
        self.notify(if copied {
            "Guide copié, colle-le où tu veux"
        } else {
            "Impossible de copier le guide"
        });
    }

    pub(super) fn try_example(&mut self, code: &str) {
        match Theme::parse(code) {
            Ok(mut theme) => {
                self.sign(&mut theme);
                self.close_bench();
                self.try_theme(theme);
            }
            Err(error) => self.notify(&error.to_string()),
        }
    }
}

fn moment(file: &Path) -> Option<SystemTime> {
    fs::metadata(file).ok()?.modified().ok()
}

fn chapter(chapter: &reference::Chapter) -> Chapter {
    let member = |(key, about): &(&str, &str)| Setting {
        key: (*key).into(),
        about: (*about).into(),
        ..Setting::default()
    };
    let members: VecModel<Setting> = chapter.members.iter().map(member).collect();
    let settings: VecModel<Setting> = chapter
        .settings
        .iter()
        .map(|setting| Setting {
            key: setting.key.into(),
            about: setting.about.into(),
            values: setting.kind.label().into(),
            usual: setting.usual.into(),
        })
        .collect();
    Chapter {
        key: chapter.key.into(),
        title: chapter.title.into(),
        about: chapter.about.into(),
        members: ModelRc::new(members),
        settings: ModelRc::new(settings),
    }
}
