use rustyfy_theme::code::{self, Hand};
use rustyfy_theme::guide::{self, Block};
use rustyfy_theme::reference::{CHAPTERS, Chapter, FIGURE, Kind, LIGHT, Setting};
use slint::{Global, ModelRc};

use super::View;
use super::desk::model;
use super::history::Place;
use crate::host;
use crate::ui::{Guide, Passage, PassageKind, Tab, Workshop as WorkshopView};
use crate::words;

const MOST_FOUND: usize = 80;

struct Section {
    title: String,
    detail: String,
    passages: Vec<Passage>,
}

impl View {
    pub(super) fn open_guide(&mut self) {
        let guide = Guide::get(&self.window);
        guide.set_words("".into());
        let tabs = sections().into_iter().map(|section| Tab {
            name: section.title.into(),
            detail: section.detail.into(),
        });
        guide.set_chapters(model(tabs));
        self.read_guide(0);
        self.go(Place::Guide);
    }

    pub(super) fn read_guide(&mut self, chapter: usize) {
        let guide = Guide::get(&self.window);
        guide.set_words("".into());
        guide.set_chapter(i32::try_from(chapter).unwrap_or_default());
        let section = sections().into_iter().nth(chapter);
        guide
            .set_passages(section.map_or_else(ModelRc::default, |section| model(section.passages)));
    }

    pub(super) fn search_guide(&mut self, sought: &str) {
        let sought = words::fold(sought.trim());
        let guide = Guide::get(&self.window);
        if sought.is_empty() {
            let chapter = usize::try_from(guide.get_chapter()).unwrap_or_default();
            self.read_guide(chapter);
            return;
        }
        let found: Vec<Passage> = sections()
            .into_iter()
            .flat_map(|section| {
                let title = Passage {
                    kind: PassageKind::Title,
                    left: section.title.into(),
                    ..Passage::default()
                };
                let found: Vec<Passage> = section
                    .passages
                    .into_iter()
                    .filter(|passage| matches(passage, &sought))
                    .collect();
                let title = (!found.is_empty()).then_some(title);
                title.into_iter().chain(found)
            })
            .take(MOST_FOUND)
            .collect();
        guide.set_found(i32::try_from(found.len()).unwrap_or_default());
        guide.set_passages(model(found));
    }

    pub(super) fn copy_guide(&mut self) {
        let copied = host::copy(&guide::page());
        self.notify(if copied {
            "Guide copié, colle-le où tu veux"
        } else {
            "Impossible de copier le guide"
        });
    }

    pub(super) fn copy_example(&mut self, text: &str) {
        let copied = host::copy(text);
        self.notify(if copied {
            "Exemple copié"
        } else {
            "Impossible de copier cet exemple"
        });
    }

    pub(super) fn insert_setting(&mut self, path: &str) {
        if self.workshop.draft.is_none() {
            self.new_theme();
        }
        let Some(draft) = &mut self.workshop.draft else {
            return;
        };
        let keys: Vec<&str> = path.split('.').collect();
        let mut text = draft.hand.text.clone();
        if code::tree(&text).at(&keys).is_none() {
            let Some(stub) = code::stub_of(&keys) else {
                return;
            };
            text = code::change(&text, &keys, Some(&stub));
        }
        let caret = code::tree(&text).at(&keys).map_or(0, |node| {
            let quoted = node.span.of(&text).ends_with(['"', ']']);
            node.span.end - usize::from(quoted)
        });
        draft.change(Hand::new(text, caret), false);
        WorkshopView::get(&self.window).set_visual(false);
        self.new_theme();
    }
}

fn matches(passage: &Passage, sought: &str) -> bool {
    let text = format!(
        "{} {} {} {}",
        passage.left, passage.right, passage.detail, passage.path
    );
    !matches!(passage.kind, PassageKind::Code) && words::contains(&text, sought)
}

fn passage(kind: PassageKind, left: &str, right: &str) -> Passage {
    Passage {
        kind,
        left: left.into(),
        right: right.into(),
        ..Passage::default()
    }
}

fn sections() -> Vec<Section> {
    let mut sections: Vec<Section> = Vec::new();
    for block in guide::course() {
        let passage = match &block {
            Block::Title(title) => {
                if let Some(opening) = sections.last_mut().filter(|known| known.title.is_empty()) {
                    opening.title.clone_from(title);
                    continue;
                }
                sections.push(Section {
                    title: title.clone(),
                    detail: String::new(),
                    passages: Vec::new(),
                });
                continue;
            }
            Block::Heading(text) => passage(PassageKind::Heading, text, ""),
            Block::Text(text) => passage(PassageKind::Text, text, ""),
            Block::Point(mark, text) => passage(PassageKind::Point, mark, text),
            Block::Row(left, right) => passage(PassageKind::Row, left, right),
            Block::Code(text) => passage(PassageKind::Code, text, ""),
        };
        if sections.is_empty() {
            sections.push(Section {
                title: String::new(),
                detail: String::new(),
                passages: Vec::new(),
            });
        }
        if let Some(section) = sections.last_mut() {
            section.passages.push(passage);
        }
    }
    sections.extend(CHAPTERS.iter().map(section));
    sections
}

fn section(chapter: &'static Chapter) -> Section {
    let mut passages = vec![passage(PassageKind::Text, chapter.about, "")];
    let path = |keys: &[&str]| {
        let keys: Vec<&str> = std::iter::once(chapter.key)
            .chain(keys.iter().copied())
            .filter(|key| !key.is_empty())
            .collect();
        keys.join(".")
    };
    passages.extend(
        chapter
            .settings
            .iter()
            .map(|setting| described(setting, path(&[setting.key]))),
    );
    for members in chapter.families() {
        let Some(first) = members.first() else {
            continue;
        };
        passages.push(passage(PassageKind::Heading, "Où l’écrire", ""));
        for member in &members {
            passages.push(passage(
                PassageKind::Row,
                &path(&[member.key]),
                member.label,
            ));
        }
        passages.push(passage(PassageKind::Heading, "Ce qu’on peut y régler", ""));
        passages.extend(
            first
                .settings
                .iter()
                .map(|setting| described(setting, path(&[first.key, setting.key]))),
        );
    }
    if chapter.key == "backdrop" {
        for (title, settings) in [
            ("Dans chaque lumière de lights", LIGHT),
            ("Dans chaque forme de shapes", FIGURE),
        ] {
            passages.push(passage(PassageKind::Heading, title, ""));
            passages.extend(
                settings
                    .iter()
                    .map(|setting| described(setting, String::new())),
            );
        }
    }
    Section {
        title: chapter.title.to_owned(),
        detail: chapter.key.to_owned(),
        passages,
    }
}

fn described(setting: &Setting, path: String) -> Passage {
    let choices = match setting.kind {
        Kind::Choice(choices) | Kind::Words(choices) => {
            choices.iter().fold(String::new(), |told, (name, about)| {
                told + "\n" + name + " : " + about
            })
        }
        _ => String::new(),
    };
    let values = match setting.kind {
        Kind::Choice(_) => "un de ces mots".to_owned(),
        Kind::Words(_) => "une liste de ces mots".to_owned(),
        kind => kind.label(),
    };
    Passage {
        kind: PassageKind::Setting,
        left: setting.key.into(),
        right: format!("{}. {}{choices}", setting.label, setting.about).into(),
        detail: format!("{values}   •   de base : {}", setting.usual).into(),
        path: path.into(),
    }
}
