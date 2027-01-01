use std::time::{Duration, Instant};

use rustyfy_theme::Theme;
use rustyfy_theme::code::{self, Hand, Hint, History, Problem, Way};
use slint::{Global, TimerMode};

use super::View;
use super::history::Place;
use crate::github;
use crate::host::{self, WebPanel};
use crate::themes;
use crate::ui::{Code, Deed, Hand as Script, ThemeShelf, Workshop as WorkshopView};
use crate::with_view;

const TYPING: Duration = Duration::from_millis(900);
const FITTING: Duration = Duration::from_millis(110);
const TRIGGERS: &str = "\"$#-(";

pub struct Draft {
    pub hand: Hand,
    pub theme: Theme,
    pub faults: Vec<Problem>,
    pub hints: Vec<Hint>,
    edited: Option<String>,
    saved: String,
    history: History,
    typed: Option<Instant>,
}

impl Draft {
    fn new(text: String, theme: Theme, edited: Option<String>) -> Self {
        Self {
            saved: if edited.is_some() {
                text.clone()
            } else {
                String::new()
            },
            hand: Hand::new(text, 0),
            theme,
            faults: Vec::new(),
            hints: Vec::new(),
            edited,
            history: History::default(),
            typed: None,
        }
    }

    fn record(&mut self, before: Hand, typing: bool) {
        let now = Instant::now();
        let close = self
            .typed
            .is_some_and(|before| now.duration_since(before) < TYPING);
        if !close {
            self.history.settle();
        }
        self.typed = typing.then_some(now);
        self.history.record(before, typing);
    }

    pub fn change(&mut self, next: Hand, typing: bool) {
        let before = std::mem::replace(&mut self.hand, next);
        self.record(before, typing);
        self.hints.clear();
    }

    pub fn is_sound(&self) -> bool {
        !self.faults.iter().any(|fault| fault.grave)
    }
}

pub fn script(hand: &Hand, taken: bool) -> Script {
    let place = |place: usize| i32::try_from(place).unwrap_or_default();
    Script {
        text: hand.text.as_str().into(),
        anchor: place(hand.anchor),
        caret: place(hand.caret),
        taken,
    }
}

fn hand(script: &Script) -> Hand {
    let place = |place: i32| usize::try_from(place).unwrap_or_default();
    Hand::selecting(
        script.text.as_str(),
        place(script.anchor),
        place(script.caret),
    )
}

impl View {
    pub(super) fn new_theme(&mut self) {
        if self.workshop.draft.is_none() {
            let text = self.starter();
            self.take_up(text, None);
        }
        self.open_editor();
    }

    fn starter(&self) -> String {
        let name = code::quoted(&self.named("Mon thème"));
        let author = code::quoted(&self.settings.pseudonym);
        let worn = self.worn();
        if *worn == Theme::default() {
            return format!(
                "{{\n  // Ton thème. Ctrl+Espace montre tout ce que tu peux écrire ici.\n  \"name\": {name},\n  \"author\": {author},\n  \"vars\": {{\n    \"main\": \"#1ed760\"\n  }},\n  \"colors\": {{\n    \"accent\": \"$main\",\n    \"on-accent\": \"readable($main)\",\n    \"window\": \"#000000\",\n    \"panel\": \"#121212\"\n  }}\n}}\n"
            );
        }
        self.renamed(&self.workshop.wardrobe.source(worn), &name)
    }

    fn renamed(&self, text: &str, name: &str) -> String {
        let author = code::quoted(&self.settings.pseudonym);
        let text = code::change(text, &["name"], Some(name));
        let text = code::change(&text, &["author"], Some(&author));
        code::change(&text, &["description"], None)
    }

    pub(super) fn modify_theme(&mut self, from: ThemeShelf, index: i32) {
        let Some(theme) = self.workshop.theme(from, index) else {
            return;
        };
        let source = self.workshop.wardrobe.source(theme);
        let mine = from == ThemeShelf::Mine;
        let edited = mine.then(|| theme.slug());
        let text = if mine {
            source
        } else {
            let name = format!("{} perso", theme.name.as_str());
            self.renamed(&source, &code::quoted(&self.named(&name)))
        };
        self.close_bench();
        self.take_up(text, edited);
        self.open_editor();
    }

    pub(super) fn take_up(&mut self, text: String, edited: Option<String>) {
        let theme = Theme::parse(&text).unwrap_or_else(|_| self.worn().clone());
        self.workshop.draft = Some(Draft::new(text, theme, edited));
    }

    pub(super) fn try_text(&mut self, text: &str) {
        let author = code::quoted(&self.settings.pseudonym);
        let text = code::change(text, &["author"], Some(&author));
        self.close_bench();
        self.take_up(text, None);
        self.open_editor();
    }

    fn open_editor(&mut self) {
        self.prepare_editor();
        self.push_script();
        self.show_hints(0);
        self.follow_text();
        self.fit();
        self.go(Place::Editor);
    }

    pub(super) fn push_script(&self) {
        let view = Code::get(&self.window);
        view.set_revision(view.get_revision().wrapping_add(1));
    }

    pub(super) fn script(&self) -> Script {
        self.workshop
            .draft
            .as_ref()
            .map_or_else(Script::default, |draft| script(&draft.hand, true))
    }

    pub(super) fn step(&mut self, deed: Deed, which: i32) {
        let now = self.script();
        self.work(deed, which, "", &now);
        self.push_script();
    }

    pub(super) fn work(&mut self, deed: Deed, which: i32, key: &str, now: &Script) -> Script {
        let now = hand(now);
        let Some(draft) = &mut self.workshop.draft else {
            return script(&now, false);
        };
        match deed {
            Deed::Typed => {
                let grew = now.text.len() > draft.hand.text.len();
                let open = !draft.hints.is_empty();
                let breaks = !grew || now.text[..now.caret].ends_with(char::is_whitespace);
                draft.change(now.clone(), !breaks || !grew);
                self.follow_text();
                self.suggest(grew, open);
                return script(&now, false);
            }
            Deed::Moved => {
                if now.text == draft.hand.text && now != draft.hand {
                    draft.hints.clear();
                    draft.hand = now.clone();
                    self.show_hints(0);
                    self.look_around();
                }
                return script(&now, false);
            }
            Deed::Suggest => {
                draft.hand = now.clone();
                self.ask_hints();
                return script(&now, true);
            }
            Deed::Dismiss => {
                let open = !draft.hints.is_empty();
                draft.hints.clear();
                self.show_hints(0);
                return script(&now, open);
            }
            _ => {}
        }
        let index = usize::try_from(which).unwrap_or(usize::MAX);
        let accepted = (deed == Deed::Accept)
            .then(|| draft.hints.get(index).cloned())
            .flatten();
        let Some(next) = draft.next(deed, index, key, &now) else {
            return script(&now, false);
        };
        let stepping = matches!(deed, Deed::Undo | Deed::Redo | Deed::Visit);
        if stepping {
            draft.hand = next.clone();
            draft.hints.clear();
        } else {
            draft.hand = now;
            draft.change(next.clone(), deed == Deed::Press);
        }
        self.follow_text();
        self.show_hints(0);
        if accepted.is_some_and(|hint| hint.again) || (deed == Deed::Press && key == "\"") {
            self.ask_hints();
        }
        script(&next, true)
    }

    fn suggest(&mut self, grew: bool, open: bool) {
        let Some(draft) = &self.workshop.draft else {
            return;
        };
        let before = &draft.hand.text[..draft.hand.caret];
        let last = before.chars().next_back().unwrap_or(' ');
        let wordy = last.is_alphanumeric() || TRIGGERS.contains(last);
        let valued = last == ' ' && before.trim_end().ends_with(':');
        if (grew && (wordy || valued)) || (open && !grew) {
            self.ask_hints();
        } else {
            self.show_hints(0);
        }
    }

    pub(super) fn follow_text(&mut self) {
        let Some(draft) = &mut self.workshop.draft else {
            return;
        };
        let (theme, faults) = code::inspect(&draft.hand.text);
        draft.faults = faults;
        let sound = theme.is_some();
        if let Some(theme) = theme {
            draft.theme = theme;
        }
        let view = WorkshopView::get(&self.window);
        view.set_name(draft.theme.name.as_str().into());
        view.set_unsaved(draft.hand.text != draft.saved);
        let code = Code::get(&self.window);
        code.set_can_undo(draft.history.can_undo());
        code.set_can_redo(draft.history.can_redo());
        self.paint_code();
        self.look_around();
        self.show_tuners();
        self.follow_draft();
        if sound {
            self.fit_soon();
        }
    }

    fn fit_soon(&mut self) {
        self.workshop
            .fitting
            .start(TimerMode::SingleShot, FITTING, || {
                with_view(View::fit);
            });
    }

    fn fit(&mut self) {
        let Some(draft) = &self.workshop.draft else {
            return;
        };
        let theme = draft.theme.clone();
        if !self.stage.wears(&theme) {
            self.dress(&theme);
        }
    }

    pub(super) fn leave_editor(&mut self) {
        self.close_bench();
        self.workshop.draft = None;
        self.dress(&self.worn().clone());
        if self.history.current() == &Place::Editor {
            self.go_back();
        }
    }

    fn keep_draft(&mut self) -> Option<Theme> {
        let draft = self.workshop.draft.as_ref()?;
        if !draft.is_sound() {
            self.notify("Il reste une erreur à corriger");
            return None;
        }
        let (theme, edited) = (draft.theme.clone(), draft.edited.clone());
        if self.workshop.wardrobe.is_official(&theme) {
            self.notify("Un thème officiel porte déjà ce nom");
            return None;
        }
        let slug = theme.slug();
        if edited.as_ref() != Some(&slug) && self.workshop.wardrobe.is_mine(&slug) {
            self.notify("Tu as déjà un thème à ce nom, choisis-en un autre");
            return None;
        }
        let text = code::change(&draft.hand.text, &["$schema"], None);
        if let Err(error) = self.workshop.wardrobe.keep(theme.clone(), &text) {
            self.notify(&format!("Impossible d’enregistrer : {error}"));
            return None;
        }
        if let Some(draft) = &mut self.workshop.draft {
            draft.edited = Some(slug);
            draft.saved.clone_from(&draft.hand.text);
        }
        WorkshopView::get(&self.window).set_unsaved(false);
        theme
            .author
            .as_str()
            .clone_into(&mut self.settings.pseudonym);
        self.wear(theme.clone());
        Some(theme)
    }

    pub(super) fn save_theme(&mut self) {
        if self.keep_draft().is_some() {
            WorkshopView::get(&self.window).set_shelf(ThemeShelf::Mine);
            self.notify("Thème enregistré, tu le portes");
        }
    }

    pub(super) fn publish_theme(&mut self) {
        let Some(theme) = self.keep_draft() else {
            return;
        };
        if let Err(error) = theme.review() {
            self.notify(&format!("Pas encore publiable : {error}"));
            return;
        }
        if !WebPanel::AVAILABLE {
            self.copy_theme();
            return;
        }
        let text = self.workshop.wardrobe.source(&theme);
        let file = themes::file_name(&theme);
        let address = github::new_theme(&file, &text).unwrap_or_else(|| {
            host::copy(&text);
            self.notify("Ton thème est copié : colle-le dans la page GitHub");
            github::empty_theme(&file)
        });
        self.open_site("Publier mon thème", address);
    }

    pub(super) fn copy_theme(&mut self) {
        let copied =
            self.workshop.draft.as_ref().is_some_and(|draft| {
                host::copy(&code::change(&draft.hand.text, &["$schema"], None))
            });
        self.notify(if copied {
            "Thème copié, tu peux l’envoyer à quelqu’un"
        } else {
            "Impossible de copier le thème"
        });
    }

    pub(super) fn paste_theme(&mut self) {
        let Some(text) = host::pasted() else {
            self.notify("Rien à coller");
            return;
        };
        match Theme::parse(&text) {
            Ok(theme) => {
                let name = code::quoted(&self.named(theme.name.as_str()));
                let text = code::change(&text, &["name"], Some(&name));
                self.close_bench();
                self.take_up(text, None);
                self.open_editor();
            }
            Err(error) => self.notify(&error.to_string()),
        }
    }
}

impl Draft {
    fn next(&mut self, deed: Deed, index: usize, key: &str, now: &Hand) -> Option<Hand> {
        match deed {
            Deed::Press => now.press(key),
            Deed::Enter => Some(now.enter()),
            Deed::Erase => now.erase(),
            Deed::Indent => Some(now.indent()),
            Deed::Outdent => Some(now.outdent()),
            Deed::Comment => Some(now.comment()),
            Deed::Duplicate => Some(now.duplicate()),
            Deed::Up => now.shift(Way::Up),
            Deed::Down => now.shift(Way::Down),
            Deed::Undo => self.history.undo(now.clone()),
            Deed::Redo => self.history.redo(now.clone()),
            Deed::Tidy => {
                let (line, _) = code::position(&now.text, now.caret);
                let text = code::format(&now.text);
                let caret = code::place(&text, line, usize::MAX);
                Some(Hand::new(text, caret))
            }
            Deed::Accept => {
                let hint = self.hints.get(index)?;
                Some(Hand::new(hint.edit.apply(&now.text), hint.caret))
            }
            Deed::Snippet => {
                let snippet = code::SNIPPETS.get(index)?;
                let text = code::with_snippet(&now.text, snippet);
                let path: Vec<&str> = snippet
                    .path
                    .iter()
                    .copied()
                    .filter(|key| *key != "+")
                    .collect();
                let caret = code::tree(&text)
                    .at(&path)
                    .map_or(now.caret, |node| node.span.start);
                Some(Hand::new(text, caret))
            }
            Deed::Fix => {
                let fix = self.faults.get(index)?.fix.as_ref()?;
                let caret = fix.edit.span.start + fix.edit.text.len();
                Some(Hand::new(fix.edit.apply(&now.text), caret))
            }
            Deed::Visit => {
                let fault = self.faults.get(index)?;
                Some(Hand::selecting(
                    now.text.clone(),
                    fault.span.start,
                    fault.span.end,
                ))
            }
            Deed::Typed | Deed::Moved | Deed::Suggest | Deed::Dismiss => None,
        }
    }
}
