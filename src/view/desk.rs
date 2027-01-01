use std::rc::Rc;

use rustyfy_theme::code::{self, Ground, HintKind, Problem, Tint};
use rustyfy_theme::reference::{CHAPTERS, Chapter, Setting};
use slint::{Global, ModelRc, SharedString, VecModel};

use super::View;
use super::brushes::tone;
use super::tuners::{Ledger, pour, settings};
use crate::fonts;
use crate::ui::{
    Code, CodeFault, CodeHint, CodeLine, CodeRun, Tab, Tuner, Workshop as WorkshopView,
};

const WARNING: i32 = 1;
const GRAVE: i32 = 2;

#[derive(Default)]
pub struct Desk {
    lines: Rc<VecModel<CodeLine>>,
    grounds: Vec<(Ground, Mark)>,
    hints: Rc<VecModel<CodeHint>>,
    faults: Rc<VecModel<CodeFault>>,
    spot: Rc<VecModel<Tuner>>,
    tuners: Rc<VecModel<Tuner>>,
    fonts: Vec<String>,
    chapter: usize,
    member: usize,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Mark {
    fault: i32,
    from: i32,
    length: i32,
}

fn number(value: usize) -> i32 {
    i32::try_from(value).unwrap_or(i32::MAX)
}

pub fn model<T: Clone + 'static>(items: impl IntoIterator<Item = T>) -> ModelRc<T> {
    ModelRc::new(items.into_iter().collect::<VecModel<T>>())
}

impl View {
    pub(super) fn prepare_editor(&mut self) {
        let desk = &mut self.workshop.desk;
        if desk.fonts.is_empty() {
            desk.fonts = fonts::names();
        }
        let code = Code::get(&self.window);
        code.set_lines(ModelRc::from(Rc::clone(&desk.lines)));
        code.set_hints(ModelRc::from(Rc::clone(&desk.hints)));
        code.set_faults(ModelRc::from(Rc::clone(&desk.faults)));
        code.set_spot(ModelRc::from(Rc::clone(&desk.spot)));
        code.set_snippets(model(code::SNIPPETS.iter().map(|snippet| CodeHint {
            label: snippet.label.into(),
            about: snippet.about.into(),
            ..CodeHint::default()
        })));
        let view = WorkshopView::get(&self.window);
        view.set_tuners(ModelRc::from(Rc::clone(&desk.tuners)));
        view.set_fonts(model(desk.fonts.iter().map(SharedString::from)));
        view.set_chapters(model(CHAPTERS.iter().map(|chapter| Tab {
            name: chapter.title.into(),
            detail: chapter.about.into(),
        })));
        self.open_chapter(self.workshop.desk.chapter);
    }

    pub(super) fn paint_code(&mut self) {
        let Some(draft) = &self.workshop.draft else {
            return;
        };
        let text = &draft.hand.text;
        let palette = draft.theme.palette(self.stage.tint());
        let grounds: Vec<(Ground, Mark)> = code::paint(text, &palette)
            .into_iter()
            .map(|ground| {
                let length = ground.runs.last().map_or(0, |run| run.text.len());
                let mark = mark(text, &ground, length, &draft.faults);
                (ground, mark)
            })
            .collect();
        let widest = text.split('\n').map(|row| row.chars().count()).max();
        let code = Code::get(&self.window);
        code.set_widest(number(widest.unwrap_or_default()));
        code.set_grave(number(
            draft.faults.iter().filter(|fault| fault.grave).count(),
        ));
        let desk = &mut self.workshop.desk;
        desk.faults.set_vec(
            draft
                .faults
                .iter()
                .map(|fault| CodeFault {
                    line: number(code::position(text, fault.span.start).0),
                    message: fault.message.as_str().into(),
                    grave: fault.grave,
                    fix: fault
                        .fix
                        .as_ref()
                        .map(|fix| fix.label.as_str())
                        .unwrap_or_default()
                        .into(),
                })
                .collect::<Vec<_>>(),
        );
        for (row, (ground, mark)) in grounds.iter().enumerate() {
            let same = desk.grounds.get(row).is_some_and(|(known, marked)| {
                marked == mark
                    && known.indent == ground.indent
                    && known.runs == ground.runs
                    && known.shades == ground.shades
            });
            if same {
                continue;
            }
            let line = line(ground, *mark);
            if row < desk.grounds.len() {
                slint::Model::set_row_data(&*desk.lines, row, line);
            } else {
                desk.lines.push(line);
            }
        }
        for row in (grounds.len()..desk.grounds.len()).rev() {
            desk.lines.remove(row);
        }
        desk.grounds = grounds;
    }

    pub(super) fn ask_hints(&mut self) {
        let Some(draft) = &mut self.workshop.draft else {
            return;
        };
        let hand = &draft.hand;
        let completion = code::complete(&hand.text, hand.caret, &self.workshop.desk.fonts);
        let useless = completion.hints.len() == 1
            && completion
                .hints
                .first()
                .is_some_and(|hint| hint.edit.apply(&hand.text) == hand.text);
        draft.hints = if useless {
            Vec::new()
        } else {
            completion.hints
        };
        self.show_hints(completion.start);
    }

    pub(super) fn show_hints(&self, start: usize) {
        let Some(draft) = &self.workshop.draft else {
            return;
        };
        let code = Code::get(&self.window);
        let (line, column) = code::position(&draft.hand.text, start);
        code.set_hint_line(number(line));
        code.set_hint_column(number(column));
        let hints: Vec<CodeHint> = draft
            .hints
            .iter()
            .map(|hint| CodeHint {
                label: hint.label.as_str().into(),
                detail: hint.detail.as_str().into(),
                about: hint.about.as_str().into(),
                kind: kind(hint.kind),
                shaded: hint.shade.is_some(),
                shade: hint.shade.map(tone).unwrap_or_default(),
            })
            .collect();
        if !hints.is_empty() || slint::Model::row_count(&*self.workshop.desk.hints) > 0 {
            self.workshop.desk.hints.set_vec(hints);
        }
    }

    pub(super) fn look_around(&mut self) {
        let Some(draft) = &self.workshop.draft else {
            return;
        };
        let (text, caret) = (&draft.hand.text, draft.hand.caret);
        let code = Code::get(&self.window);
        let (line, column) = code::position(text, caret);
        code.set_line(number(line));
        code.set_column(number(column));
        let help = code::help(text, caret);
        let (mut title, mut about, mut path) = (String::new(), String::new(), Vec::new());
        let mut setting = None;
        if let Some(help) = help {
            (title, about, path, setting) = (help.title, help.about, help.path, help.setting);
        }
        code.set_title(title.into());
        code.set_about(about.into());
        code.set_path(path.join(".").into());
        let ledger = Ledger::new(text, draft.theme.palette(self.stage.tint()));
        let tuners = setting.map(|setting| {
            while path.last().is_some_and(|key| key != setting.key) {
                path.pop();
            }
            path.pop();
            ledger.tuner(&path, setting)
        });
        pour(&self.workshop.desk.spot, tuners.into_iter().collect());
    }

    pub(super) fn open_chapter(&mut self, chapter: usize) {
        let desk = &mut self.workshop.desk;
        desk.chapter = chapter;
        desk.member = 0;
        let Some(chapter) = CHAPTERS.get(chapter) else {
            return;
        };
        let view = WorkshopView::get(&self.window);
        view.set_chapter(number(desk.chapter));
        view.set_member(0);
        view.set_about(chapter.about.into());
        view.set_members(model(chapter.members.iter().map(|member| Tab {
            name: member.name.into(),
            detail: member.label.into(),
        })));
        desk.tuners.clear();
        self.show_tuners();
    }

    pub(super) fn open_member(&mut self, member: usize) {
        self.workshop.desk.member = member;
        WorkshopView::get(&self.window).set_member(number(member));
        self.workshop.desk.tuners.clear();
        self.show_tuners();
    }

    pub(super) fn show_tuners(&mut self) {
        let Some(draft) = &self.workshop.draft else {
            return;
        };
        let desk = &self.workshop.desk;
        let Some((path, shown)) = shelf(desk.chapter, desk.member) else {
            return;
        };
        let ledger = Ledger::new(&draft.hand.text, draft.theme.palette(self.stage.tint()));
        pour(&desk.tuners, settings(&ledger, &path, shown));
    }
}

fn shelf(chapter: usize, member: usize) -> Option<(Vec<String>, &'static [Setting])> {
    let chapter: &'static Chapter = CHAPTERS.get(chapter)?;
    let mut path = Vec::new();
    if !chapter.key.is_empty() {
        path.push(chapter.key.to_owned());
    }
    if chapter.members.is_empty() {
        return Some((path, chapter.settings));
    }
    let member = chapter.members.get(member)?;
    path.push(member.key.to_owned());
    Some((path, member.settings))
}

fn mark(text: &str, ground: &Ground, length: usize, faults: &[Problem]) -> Mark {
    let row = text
        .get(ground.start..)
        .and_then(|rest| rest.split('\n').next())
        .unwrap_or_default();
    let end = ground.start + row.len().max(length);
    let fault = faults
        .iter()
        .filter(|fault| fault.span.start <= end && fault.span.end >= ground.start)
        .filter(|fault| fault.span.start >= ground.start || fault.span.end > ground.start)
        .max_by_key(|fault| fault.grave);
    let Some(fault) = fault else {
        return Mark::default();
    };
    let from = fault.span.start.max(ground.start) - ground.start;
    let to = (fault.span.end.min(end) - ground.start).max(from);
    let count =
        |range: std::ops::Range<usize>| row.get(range).map_or(0, |part| part.chars().count());
    Mark {
        fault: if fault.grave { GRAVE } else { WARNING },
        from: number(count(0..from.min(row.len()))),
        length: number(count(from.min(row.len())..to.min(row.len())).max(1)),
    }
}

fn line(ground: &Ground, mark: Mark) -> CodeLine {
    CodeLine {
        runs: model(ground.runs.iter().map(|run| CodeRun {
            column: number(run.column),
            text: run.text.as_str().into(),
            tint: tint(run.tint),
        })),
        shades: model(ground.shades.iter().take(3).copied().map(tone)),
        indent: number(ground.indent),
        fault: mark.fault,
        from: mark.from,
        length: mark.length,
    }
}

fn tint(tint: Tint) -> i32 {
    match tint {
        Tint::Sign => 0,
        Tint::Group => 1,
        Tint::Key => 2,
        Tint::Text => 3,
        Tint::Color => 4,
        Tint::Variable => 5,
        Tint::Function => 6,
        Tint::Number => 7,
        Tint::Word => 8,
        Tint::Note => 9,
    }
}

fn kind(kind: HintKind) -> i32 {
    match kind {
        HintKind::Group => 1,
        HintKind::Setting => 2,
        HintKind::Font | HintKind::Choice => 3,
        HintKind::Color => 4,
        HintKind::Variable => 5,
        HintKind::Function => 6,
        HintKind::Number => 7,
        HintKind::Snippet => 8,
    }
}
