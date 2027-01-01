mod colors;

use std::collections::BTreeSet;

use super::format::quoted;
use super::place::{Shelf, Spot, chapters, setting_at, shelf, spot};
use super::snippets::SNIPPETS;
use super::tree::{Content, Node};
use super::words::{fold, resemblance};
use super::{Edit, Span, edit, tree};
use crate::Color;
use crate::reference::{Kind, Setting, identity};

const MOST: usize = 60;
const MOST_FONTS: usize = 40;
const BY_MEANING: usize = 3;
const SNIPPET: usize = 5;
const ITEM: &str = "+";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HintKind {
    Group,
    Setting,
    Color,
    Function,
    Variable,
    Number,
    Choice,
    Font,
    Snippet,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hint {
    pub label: String,
    pub detail: String,
    pub about: String,
    pub kind: HintKind,
    pub shade: Option<Color>,
    pub edit: Edit,
    pub caret: usize,
    pub again: bool,
}

#[derive(Debug, Default)]
pub struct Completion {
    pub hints: Vec<Hint>,
    pub start: usize,
}

struct Draft {
    rank: usize,
    label: String,
    detail: String,
    about: String,
    kind: HintKind,
    shade: Option<Color>,
    text: String,
    again: bool,
}

struct Desk<'a> {
    text: &'a str,
    root: Node,
    spot: Spot,
    sought: String,
    fonts: &'a [String],
    drafts: Vec<Draft>,
}

const CARET: char = '\u{1}';

pub fn complete(text: &str, caret: usize, fonts: &[String]) -> Completion {
    let Some(spot) = spot(text, caret) else {
        return Completion::default();
    };
    let mut desk = Desk {
        text,
        root: tree(text),
        sought: fold(spot.typed.trim()),
        spot,
        fonts,
        drafts: Vec::new(),
    };
    if desk.spot.is_key {
        desk.keys();
    } else {
        desk.values();
    }
    desk.finish()
}

impl Draft {
    fn new(kind: HintKind, label: &str, text: String) -> Self {
        Self {
            rank: 0,
            label: label.to_owned(),
            detail: String::new(),
            about: String::new(),
            kind,
            shade: None,
            text,
            again: false,
        }
    }
}

impl Desk<'_> {
    fn finish(mut self) -> Completion {
        self.drafts.sort_by_key(|draft| draft.rank);
        self.drafts.truncate(MOST);
        let spot = &self.spot;
        let (start, before) = match spot.follows {
            Some(end) => {
                let between = self.text.get(end..spot.span.start).unwrap_or_default();
                (end, format!(",{between}"))
            }
            None => (spot.span.start, String::new()),
        };
        let after = if spot.needs_comma && !spot.paired {
            ","
        } else {
            ""
        };
        let indent = self.indent();
        let hints = self
            .drafts
            .into_iter()
            .map(|draft| {
                let body = draft.text.replace('\n', &format!("\n{indent}"));
                let text = format!("{before}{body}{after}");
                let place = text.find(CARET).unwrap_or(text.len() - after.len());
                Hint {
                    label: draft.label,
                    detail: draft.detail,
                    about: draft.about,
                    kind: draft.kind,
                    shade: draft.shade,
                    edit: Edit {
                        span: Span::new(start, spot.span.end),
                        text: text.replace(CARET, ""),
                    },
                    caret: start + place,
                    again: draft.again,
                }
            })
            .collect();
        Completion {
            hints,
            start: self.spot.span.start,
        }
    }

    fn indent(&self) -> String {
        let start = self.spot.span.start;
        let line = self.text[..start].rfind('\n').map_or(0, |end| end + 1);
        self.text[line..start]
            .chars()
            .take_while(|letter| *letter == ' ')
            .collect()
    }

    fn rank(&self, name: &str, meaning: &str) -> Option<usize> {
        let by_name = resemblance(&self.sought, name);
        let by_meaning = || {
            let found = resemblance(&self.sought, &fold(meaning))?;
            (self.sought.len() > 2 && found < 3).then_some(BY_MEANING + found)
        };
        match by_name {
            Some(rank) if rank < BY_MEANING => Some(rank),
            other => by_meaning().or(other),
        }
    }

    fn keys(&mut self) {
        let path: Vec<&str> = self.spot.path.iter().map(String::as_str).collect();
        let group = self.root.at(&path);
        let used: BTreeSet<String> = group
            .map_or(&[][..], Node::entries)
            .iter()
            .filter(|entry| !entry.key_span.holds(self.spot.span.start.max(1)))
            .filter(|entry| entry.key_span != self.spot.span)
            .map(|entry| entry.key.clone())
            .collect();
        match shelf(&self.spot.path) {
            Some(Shelf::Root) => {
                self.settings(identity(), &used);
                self.chapters(&used);
            }
            Some(Shelf::Settings(settings)) => self.settings(settings, &used),
            Some(Shelf::Members(members)) => {
                for member in members.iter().filter(|member| !used.contains(member.key)) {
                    self.group(member.key, member.label, "");
                }
            }
            Some(Shelf::Variables) | None => return,
        }
        self.snippets(&used);
    }

    fn chapters(&mut self, used: &BTreeSet<String>) {
        for chapter in chapters().filter(|chapter| !used.contains(chapter.key)) {
            self.group(chapter.key, chapter.title, chapter.about);
        }
        if !used.contains("vars") {
            self.group(
                "vars",
                "Variables",
                "Tes propres valeurs, à réutiliser partout avec $nom",
            );
        }
    }

    fn group(&mut self, key: &str, title: &str, about: &str) {
        if let Some(rank) = self.rank(key, &format!("{title} {about}")) {
            let text = format!("{}: {{\n  {CARET}\n}}", quoted(key));
            self.key(
                key,
                Draft {
                    rank,
                    detail: title.to_owned(),
                    about: about.to_owned(),
                    again: true,
                    ..Draft::new(HintKind::Group, key, text)
                },
            );
        }
    }

    fn settings(&mut self, settings: &[Setting], used: &BTreeSet<String>) {
        for setting in settings
            .iter()
            .filter(|setting| !used.contains(setting.key))
        {
            let meaning = format!("{} {}", setting.label, setting.about);
            let Some(rank) = self.rank(setting.key, &meaning) else {
                continue;
            };
            let (value, again) = stub(setting);
            let text = format!("{}: {value}", quoted(setting.key));
            self.key(
                setting.key,
                Draft {
                    rank,
                    detail: setting.label.to_owned(),
                    about: format!(
                        "{}. {}. De base : {}",
                        setting.about,
                        setting.kind.label(),
                        setting.usual
                    ),
                    again,
                    ..Draft::new(HintKind::Setting, setting.key, text)
                },
            );
        }
    }

    fn key(&mut self, key: &str, mut draft: Draft) {
        if self.spot.paired {
            draft.text = quoted(key);
            draft.again = false;
        }
        self.drafts.push(draft);
    }

    fn snippets(&mut self, used: &BTreeSet<String>) {
        if self.spot.paired {
            return;
        }
        let here: Vec<&str> = self.spot.path.iter().map(String::as_str).collect();
        for snippet in SNIPPETS {
            let Some((key, parents)) = snippet.path.split_last() else {
                continue;
            };
            if parents != here || used.contains(*key) || *key == ITEM {
                continue;
            }
            let meaning = format!("{} {}", snippet.label, snippet.words);
            if let Some(rank) = self.rank(&fold(snippet.label), &meaning) {
                let text = format!("{}: {}", quoted(key), snippet.text);
                self.drafts.push(Draft {
                    rank: rank + SNIPPET,
                    detail: (*key).to_owned(),
                    about: snippet.about.to_owned(),
                    ..Draft::new(HintKind::Snippet, snippet.label, text)
                });
            }
        }
    }

    fn values(&mut self) {
        let Some(setting) = setting_at(&self.spot.path) else {
            self.free_value();
            return;
        };
        let item = self
            .spot
            .path
            .last()
            .is_some_and(|key| key.parse::<usize>().is_ok());
        match setting.kind {
            Kind::Line(_) => {}
            Kind::Font => self.font(),
            Kind::Color => self.colors(true),
            Kind::Ink => self.colors(false),
            Kind::Inks => {
                self.colors(false);
                if !item {
                    self.gradients();
                }
            }
            Kind::Number(least, most, unit) => self.numbers(setting, least, most, unit),
            Kind::Choice(choices) => self.choices(choices),
            Kind::Words(choices) if item => self.choices(choices),
            Kind::Words(_) => self.open_list(&format!("[\"{CARET}\"]"), setting),
            Kind::Switch => self.switches(setting),
            Kind::List(..) if item => self.items(),
            Kind::List(..) => self.open_list(&format!("[\n  {CARET}\n]"), setting),
        }
    }

    fn free_value(&mut self) {
        if self.spot.path.first().is_some_and(|first| first == "vars") {
            self.colors(false);
            self.gradients();
        }
    }

    fn font(&mut self) {
        let fonts = self.fonts;
        let found: Vec<(usize, &String)> = fonts
            .iter()
            .filter_map(|font| Some((resemblance(&self.sought, &fold(font))?, font)))
            .filter(|(rank, _)| *rank < BY_MEANING)
            .take(MOST_FONTS)
            .collect();
        for (rank, font) in found {
            self.drafts.push(Draft {
                rank,
                detail: "installée".to_owned(),
                ..Draft::new(HintKind::Font, font, quoted(font))
            });
        }
    }

    fn numbers(&mut self, setting: &Setting, least: u16, most: u16, unit: &str) {
        let usual = setting.usual.parse().ok();
        let quarter = (most - least) / 4;
        let mut steps: Vec<u16> = usual.into_iter().collect();
        for step in [
            least,
            least + quarter,
            least + 2 * quarter,
            most - quarter,
            most,
        ] {
            if !steps.contains(&step) {
                steps.push(step);
            }
        }
        for step in steps {
            let text = step.to_string();
            if !text.starts_with(&self.sought) {
                continue;
            }
            let detail = match step {
                step if Some(step) == usual => "de base",
                step if step == least => "le moins",
                step if step == most => "le plus",
                _ => "",
            };
            self.drafts.push(Draft {
                detail: detail.to_owned(),
                about: format!("{}. De {least} à {most} {unit}", setting.about),
                ..Draft::new(HintKind::Number, &text, text.clone())
            });
        }
        self.variables(|content| matches!(content, Content::Number(_)));
    }

    fn choices(&mut self, choices: &[(&str, &str)]) {
        for (name, about) in choices {
            if let Some(rank) = self.rank(name, about) {
                self.drafts.push(Draft {
                    rank,
                    detail: (*about).to_owned(),
                    ..Draft::new(HintKind::Choice, name, quoted(name))
                });
            }
        }
    }

    fn switches(&mut self, setting: &Setting) {
        for (name, about) in [("true", "Oui"), ("false", "Non")] {
            if name.starts_with(&self.sought) {
                let usual = if setting.usual == name {
                    ", de base"
                } else {
                    ""
                };
                self.drafts.push(Draft {
                    detail: format!("{about}{usual}"),
                    ..Draft::new(HintKind::Choice, name, name.to_owned())
                });
            }
        }
    }

    fn open_list(&mut self, text: &str, setting: &Setting) {
        self.drafts.push(Draft {
            detail: setting.label.to_owned(),
            about: setting.about.to_owned(),
            again: true,
            ..Draft::new(HintKind::Snippet, "[ ]", text.to_owned())
        });
    }

    fn items(&mut self) {
        let mut here: Vec<&str> = self.spot.path.iter().map(String::as_str).collect();
        here.pop();
        here.push(ITEM);
        for snippet in SNIPPETS.iter().filter(|snippet| snippet.path == here) {
            self.drafts.push(Draft {
                about: snippet.about.to_owned(),
                ..Draft::new(HintKind::Snippet, snippet.label, snippet.text.to_owned())
            });
        }
    }
}

fn stub(setting: &Setting) -> (String, bool) {
    let text = || (format!("\"{CARET}\""), true);
    match setting.kind {
        Kind::Line(_) => (format!("\"{CARET}\""), false),
        Kind::Font | Kind::Color | Kind::Ink | Kind::Inks | Kind::Choice(_) => text(),
        Kind::Words(_) => (format!("[\"{CARET}\"]"), true),
        Kind::Switch => ((setting.usual != "true").to_string(), false),
        Kind::Number(least, most, _) => {
            let usual: Option<u16> = setting.usual.parse().ok();
            let value = usual
                .filter(|usual| *usual > least)
                .unwrap_or(least + (most - least) / 3);
            (value.to_string(), false)
        }
        Kind::List(..) => (format!("[\n  {CARET}\n]"), true),
    }
}

pub fn stub_of(path: &[&str]) -> Option<String> {
    let path: Vec<String> = path.iter().map(|key| (*key).to_owned()).collect();
    setting_at(&path).map(|setting| stub(setting).0.replace(CARET, ""))
}

pub fn with_snippet(text: &str, snippet: &super::Snippet) -> String {
    let root = tree(text);
    let Some((last, parents)) = snippet.path.split_last() else {
        return text.to_owned();
    };
    if *last != ITEM {
        let indented = snippet
            .text
            .replace('\n', &format!("\n{}", "  ".repeat(snippet.path.len())));
        return edit::insertion(text, &root, snippet.path, &indented)
            .map_or_else(|| text.to_owned(), |edit| edit.apply(text));
    }
    let listed = match root.at(parents).map(|node| (&node.content, node.span)) {
        Some((Content::List(items), span)) if !items.is_empty() => {
            let end = items.last().map_or(span.end - 1, |item| item.span.end);
            let edit = Edit {
                span: Span::new(end, end),
                text: format!(",\n      {}", snippet.text),
            };
            return edit.apply(text);
        }
        _ => format!("[\n      {}\n    ]", snippet.text),
    };
    super::change(text, parents, Some(&listed))
}

#[cfg(test)]
mod tests;
