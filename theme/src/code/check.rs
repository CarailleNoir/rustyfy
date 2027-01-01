mod hues;
mod value;

pub use hues::named;

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Map, Value};

use super::edit::removal;
use super::lexer::Span;
use super::tree::{Content, Entry, Node};
use super::words::closest;
use super::{Edit, Fix, Problem, format::quoted};
use crate::reference::{CHAPTERS, Chapter, Setting, identity};

const DEEPEST_VARIABLE: usize = 8;
const VARIABLES: &str = "vars";
const SCHEMA: &str = "$schema";

pub struct Checker<'a> {
    text: &'a str,
    root: &'a Node,
    variables: BTreeMap<&'a str, &'a Node>,
    used: BTreeSet<String>,
    problems: Vec<Problem>,
}

pub fn check(text: &str, root: &Node) -> (Value, Vec<Problem>) {
    let variables = root
        .entry(VARIABLES)
        .map_or(&[][..], |entry| entry.value.entries());
    let mut checker = Checker {
        text,
        root,
        variables: variables
            .iter()
            .map(|entry| (entry.key.as_str(), &entry.value))
            .collect(),
        used: BTreeSet::new(),
        problems: Vec::new(),
    };
    let value = checker.theme();
    (value, checker.problems)
}

pub fn blame(root: &Node, place: &str) -> Span {
    let paths: &[&[&str]] = match place {
        "texte sur les menus" => &[&["zones", "menu"], &["zones", "all"], &["colors", "menu"]],
        "texte sur menu" => &[&["colors", "menu"], &["colors", "text"]],
        "texte sur fenêtre" => &[&["colors", "window"], &["colors", "text"]],
        "texte secondaire sur panneau" => &[&["colors", "subdued"], &["colors", "panel"]],
        "icône sur couleur principale" => &[&["colors", "on-accent"], &["colors", "accent"]],
        "texte sur la bibliothèque" => &[&["zones", "library"], &["zones", "all"]],
        "texte sur le panneau de droite" => &[&["zones", "side"], &["zones", "all"]],
        "texte sur la page" => &[&["zones", "page"], &["zones", "all"]],
        "texte sur la barre du haut" => &[&["zones", "top"], &["zones", "all"]],
        "texte sur la barre de lecture" => &[&["zones", "player"], &["zones", "all"]],
        "texte sur les bulles" => &[&["parts", "bubbles"], &["parts", "all"]],
        "texte sur les filtres" => &[&["parts", "chips"], &["parts", "all"]],
        "texte sur les boutons" => &[&["parts", "buttons"], &["parts", "all"]],
        "texte sur les cartes" => &[&["parts", "cards"], &["parts", "all"]],
        "texte sur les raccourcis" => &[&["parts", "tiles"], &["parts", "all"]],
        "texte sur les lignes" => &[&["parts", "rows"]],
        "texte sur les champs" => &[&["parts", "fields"], &["parts", "all"]],
        place if place.starts_with("texte sur le décor") => {
            &[&["backdrop", "fill"], &["backdrop"]]
        }
        _ => &[&["colors", "text"], &["colors", "panel"]],
    };
    paths
        .iter()
        .chain([&["colors"][..]].iter())
        .find_map(|path| {
            let (key, parents) = path.split_last()?;
            root.at(parents)?.entry(key)
        })
        .map_or(Span::default(), |entry| entry.key_span)
}

impl Checker<'_> {
    fn theme(&mut self) -> Value {
        let mut theme = Map::new();
        let root = self.root;
        let known: Vec<&str> = identity()
            .iter()
            .map(|setting| setting.key)
            .chain(CHAPTERS.iter().map(|chapter| chapter.key))
            .chain([VARIABLES])
            .collect();
        for (index, entry) in root.entries().iter().enumerate() {
            if self.is_twice(root.entries(), index) || entry.key == SCHEMA {
                continue;
            }
            if entry.key == VARIABLES {
                self.names(&entry.value);
                continue;
            }
            let value =
                if let Some(setting) = identity().iter().find(|setting| setting.key == entry.key) {
                    self.value(setting.kind, &entry.value)
                } else if let Some(chapter) = Chapter::named(&entry.key) {
                    self.chapter(chapter, &entry.value)
                } else {
                    self.unknown(entry, known.iter().copied());
                    None
                };
            if let Some(value) = value {
                theme.insert(entry.key.clone(), value);
            }
        }
        self.needed(root, identity());
        self.cycles();
        self.idle();
        self.unused();
        theme.into()
    }

    fn chapter(&mut self, chapter: &Chapter, node: &Node) -> Option<Value> {
        if chapter.members.is_empty() {
            return self.group(chapter.settings, node);
        }
        let entries = self.entries(node)?;
        let mut content = Map::new();
        for (index, entry) in entries.iter().enumerate() {
            if self.is_twice(entries, index) {
                continue;
            }
            let Some(member) = chapter.member(&entry.key) else {
                self.unknown(entry, chapter.members.iter().map(|member| member.key));
                continue;
            };
            if let Some(value) = self.group(member.settings, &entry.value) {
                content.insert(entry.key.clone(), value);
            }
        }
        Some(content.into())
    }

    fn group(&mut self, settings: &[Setting], node: &Node) -> Option<Value> {
        let entries = self.entries(node)?;
        let mut content = Map::new();
        for (index, entry) in entries.iter().enumerate() {
            if self.is_twice(entries, index) {
                continue;
            }
            let Some(setting) = settings.iter().find(|setting| setting.key == entry.key) else {
                self.unknown(entry, settings.iter().map(|setting| setting.key));
                continue;
            };
            if let Some(value) = self.value(setting.kind, &entry.value) {
                content.insert(entry.key.clone(), value);
            }
        }
        self.needed(node, settings);
        Some(content.into())
    }

    fn entries<'n>(&mut self, node: &'n Node) -> Option<&'n [Entry]> {
        match &node.content {
            Content::Group(entries) => Some(entries),
            Content::Missing => None,
            _ => {
                self.refuse(node.span, "ici il faut un groupe entre accolades { }", None);
                None
            }
        }
    }

    fn needed(&mut self, node: &Node, settings: &[Setting]) {
        for setting in settings.iter().filter(|setting| setting.needed) {
            if node.entry(setting.key).is_some() {
                continue;
            }
            let usual = match setting.key {
                "name" => "\"Mon thème\"",
                "shape" => "\"circle\"",
                "color" => "\"accent 40%\"",
                _ => "50",
            };
            let fix = super::insertion(self.text, node, &[setting.key], usual);
            let opening = Span::new(node.span.start, node.span.end.min(node.span.start + 1));
            self.refuse(
                opening,
                &format!("il manque « {} »", setting.key),
                fix.map(|edit| (format!("Ajouter {}", setting.key), edit)),
            );
        }
    }

    fn is_twice(&mut self, entries: &[Entry], index: usize) -> bool {
        let Some((entry, before)) = entries
            .get(index)
            .and_then(|entry| Some((entry, entries.get(..index)?)))
        else {
            return false;
        };
        let twice = before.iter().any(|other| other.key == entry.key);
        if twice {
            let message = format!("« {} » est écrit deux fois", entry.key);
            self.refuse(entry.key_span, &message, None);
        }
        twice
    }

    fn unknown<'k>(&mut self, entry: &Entry, known: impl Iterator<Item = &'k str>) {
        let known: Vec<&str> = known.filter(|key| !key.is_empty()).collect();
        let wrong = &entry.key;
        if let Some(right) = closest(wrong, known.iter().copied()) {
            let message = format!("« {wrong} » n’existe pas, tu voulais écrire « {right} » ?");
            self.refuse_word(entry.key_span, &message, right);
            return;
        }
        let elsewhere = home(wrong);
        let message = elsewhere.map_or_else(
            || format!("« {wrong} » n’existe pas ici, choix : {}", known.join(", ")),
            |place| format!("« {wrong} » ne va pas ici, mets-le dans {place}"),
        );
        self.refuse(entry.key_span, &message, None);
    }

    fn names(&mut self, node: &Node) {
        let Some(entries) = self.entries(node) else {
            return;
        };
        for (index, entry) in entries.iter().enumerate() {
            self.is_twice(entries, index);
            let fine = !entry.key.is_empty()
                && entry
                    .key
                    .chars()
                    .all(|letter| matches!(letter, 'a'..='z' | '0'..='9' | '-'));
            if !fine {
                self.refuse(
                    entry.key_span,
                    "un nom de variable s’écrit en minuscules, sans espace ni accent",
                    None,
                );
            }
            if let Content::Group(_) = entry.value.content {
                self.refuse(
                    entry.value.span,
                    "une variable contient une couleur, un nombre, un texte ou un dégradé",
                    None,
                );
            }
        }
    }

    fn unused(&mut self) {
        let forgotten: Vec<(Span, String)> = self
            .root
            .entry(VARIABLES)
            .into_iter()
            .flat_map(|entry| entry.value.entries())
            .filter(|entry| !self.used.contains(&entry.key))
            .map(|entry| (entry.key_span, entry.key.clone()))
            .collect();
        for (span, key) in forgotten {
            let fix = removal(self.text, self.root, &[VARIABLES, &key]);
            self.warn(
                span,
                &format!("« ${key} » ne sert nulle part"),
                fix.map(|edit| ("Enlever".to_owned(), edit)),
            );
        }
    }

    fn idle(&mut self) {
        let root = self.root;
        let holds = |path: &[&str], wanted: &str| {
            root.at(path)
                .is_some_and(|node| node.content == Content::Text(wanted.to_owned()))
        };
        let mut idle = Vec::new();
        if let Some(backdrop) = root.entry("backdrop") {
            let covered = holds(&["backdrop", "source"], "cover");
            let patterned = backdrop.value.entry("pattern").is_some()
                && !holds(&["backdrop", "pattern"], "none");
            for entry in backdrop.value.entries() {
                let reason = match entry.key.as_str() {
                    "blur" | "saturation" if !covered => "il faut source : cover",
                    "fill" | "gradient" if covered => "la pochette le recouvre",
                    key if key.starts_with("pattern-") && !patterned => "il faut choisir pattern",
                    _ => continue,
                };
                idle.push((entry.key_span, reason));
            }
        }
        for zone in root
            .entry("zones")
            .map_or(&[][..], |zones| zones.value.entries())
        {
            let bordered = zone.value.entry("border").is_some()
                || root.at(&["zones", "all", "border"]).is_some()
                || zone.key == "all";
            if let Some(entry) = zone.value.entry("border-fill").filter(|_| !bordered) {
                idle.push((entry.key_span, "il faut aussi border"));
            }
        }
        for (span, reason) in idle {
            self.warn(span, &format!("sans effet : {reason}"), None);
        }
    }

    fn refuse(&mut self, span: Span, message: &str, fix: Option<(String, Edit)>) {
        self.report(span, message, true, fix);
    }

    fn refuse_word(&mut self, span: Span, message: &str, right: &str) {
        let edit = Edit {
            span,
            text: quoted(right),
        };
        self.refuse(span, message, Some((format!("Écrire {right}"), edit)));
    }

    fn warn(&mut self, span: Span, message: &str, fix: Option<(String, Edit)>) {
        self.report(span, message, false, fix);
    }

    fn report(&mut self, span: Span, message: &str, grave: bool, fix: Option<(String, Edit)>) {
        self.problems.push(Problem {
            span,
            message: message.to_owned(),
            grave,
            fix: fix.map(|(label, edit)| Fix { label, edit }),
        });
    }
}

fn home(key: &str) -> Option<String> {
    CHAPTERS.iter().find_map(|chapter| {
        let inside = |settings: &[Setting]| settings.iter().any(|setting| setting.key == key);
        if chapter.key.is_empty() {
            return inside(chapter.settings).then(|| "la racine du fichier".to_owned());
        }
        if inside(chapter.settings) {
            return Some(chapter.key.to_owned());
        }
        let member = chapter
            .members
            .iter()
            .find(|member| member.key == key || inside(member.settings))?;
        Some(if member.key == key {
            chapter.key.to_owned()
        } else {
            format!("{}.{}", chapter.key, member.key)
        })
    })
}

#[cfg(test)]
mod tests {
    use crate::code::read;

    fn first(text: &str) -> String {
        read(text)
            .problems
            .first()
            .map(|problem| problem.message.clone())
            .unwrap_or_default()
    }

    fn mended(text: &str) -> String {
        read(text)
            .problems
            .first()
            .and_then(|problem| problem.fix.as_ref())
            .map_or_else(|| text.to_owned(), |fix| fix.edit.apply(text))
    }

    #[test]
    fn every_mistake_is_found_in_one_go() {
        let reading = read(
            r##"{"name":"a","colors":{"accnt":"#ffffff","text":"blu"},"shape":{"gap":900},"zones":{"al":{}}}"##,
        );
        assert_eq!(reading.problems.len(), 4);
    }

    #[test]
    fn mistakes_come_with_their_correction() {
        for (wrong, right) in [
            (
                r#"{"name":"a","shape":{"gap":"8"}}"#,
                r#"{"name":"a","shape":{"gap":8}}"#,
            ),
            (
                r#"{"name":"a","shape":{"gap":900}}"#,
                r#"{"name":"a","shape":{"gap":32}}"#,
            ),
            (
                r##"{"name":"a","colors":{"text":"#fff"}}"##,
                r##"{"name":"a","colors":{"text":"#ffffff"}}"##,
            ),
            (
                r#"{"name":"a","colors":{"text":"rouge"}}"#,
                r##"{"name":"a","colors":{"text":"#e53935"}}"##,
            ),
            (
                r#"{"name":"a","colors":{"text":"rgb(255, 0, 16)"}}"#,
                r##"{"name":"a","colors":{"text":"#ff0010"}}"##,
            ),
            (
                r#"{"name":"a","zones":{"all":{"fill":"panel 40"}}}"#,
                r#"{"name":"a","zones":{"all":{"fill":"panel 40%"}}}"#,
            ),
            (
                r#"{"name":"a","layout":{"gradients":"true"}}"#,
                r#"{"name":"a","layout":{"gradients":true}}"#,
            ),
            (
                r#"{"name":"a","layout":{"playr":"top"}}"#,
                r#"{"name":"a","layout":{"player":"top"}}"#,
            ),
            (r#"{"name":"a" "font":"b"}"#, r#"{"name":"a", "font":"b"}"#),
            (
                r#"{"name":"a","shape":{"gap":3}"#,
                "{\"name\":\"a\",\"shape\":{\"gap\":3}\n}",
            ),
        ] {
            assert_eq!(mended(wrong), right, "{}", first(wrong));
        }
    }

    #[test]
    fn variables_are_replaced_everywhere() {
        let reading = read(
            r##"{"name":"a","vars":{"glow":"#ff0000","round":12,"sky":["$glow 20%","accent"]},
            "shape":{"panels":"$round"},"colors":{"accent":"lighter($glow, 10)"},
            "zones":{"all":{"fill":"$sky"}}}"##,
        );
        assert_eq!(reading.problems, []);
        assert_eq!(reading.value["shape"]["panels"], 12);
        assert_eq!(reading.value["colors"]["accent"], "lighter(#ff0000, 10)");
        assert_eq!(reading.value["zones"]["all"]["fill"][0], "#ff0000 20%");
        assert!(reading.value.get("vars").is_none());
    }

    #[test]
    fn wrong_variables_are_explained() {
        let text = r#"{"name":"a","vars":{"a":"$b","b":"$a"},"colors":{"text":"$a"}}"#;
        assert!(first(text).contains("tourne en rond"), "{}", first(text));
        let text = r##"{"name":"a","vars":{"glow":"#ff0000"},"colors":{"text":"$glo"}}"##;
        assert!(first(text).contains("« $glow »"), "{}", first(text));
        let text = r##"{"name":"a","vars":{"glow":"#ff0000"}}"##;
        assert!(first(text).contains("nulle part"));
    }

    #[test]
    fn colors_that_chase_each_other_are_refused() {
        let text = r#"{"name":"a","colors":{"text":"panel","panel":"text"}}"#;
        assert!(first(text).contains("tourne en rond"), "{}", first(text));
    }

    #[test]
    fn useless_settings_are_pointed_out() {
        let text = r#"{"name":"a","backdrop":{"pattern-size":20}}"#;
        assert!(first(text).contains("sans effet"));
        assert!(!read(text).problems[0].grave);
    }

    #[test]
    fn a_setting_in_the_wrong_group_is_sent_home() {
        let text = r#"{"name":"a","colors":{"player-margin":3}}"#;
        assert!(first(text).contains("dans layout"), "{}", first(text));
    }
}
