use serde_json::{Value, json};

use super::{Checker, DEEPEST_VARIABLE};
use crate::code::Edit;
use crate::code::tree::{Content, Node};
use crate::code::words::closest;
use crate::reference::{Kind, Setting};
use crate::text::is_allowed;
use crate::{Ink, MOST_INKS};

const LONGEST_FONT: usize = 48;

impl Checker<'_> {
    pub(super) fn value(&mut self, kind: Kind, node: &Node) -> Option<Value> {
        let node = &self.replaced(node)?;
        match kind {
            Kind::Line(longest) => self.line(node, longest),
            Kind::Font => self.line(node, LONGEST_FONT),
            Kind::Color => self.color(node),
            Kind::Ink => self.ink(node),
            Kind::Inks => self.inks(node),
            Kind::Number(least, most, _) => self.number(node, least, most),
            Kind::Choice(choices) => self.choice(node, choices),
            Kind::Words(choices) => self.words(node, choices),
            Kind::Switch => self.switch(node),
            Kind::List(settings, most) => self.list(node, settings, most),
        }
    }

    fn replaced(&mut self, node: &Node) -> Option<Node> {
        let Content::Text(text) = &node.content else {
            return Some(node.clone());
        };
        for name in variables(text) {
            if self.variables.contains_key(name) {
                self.used.insert(name.to_owned());
                self.follow(name, 0);
                continue;
            }
            let known: Vec<&str> = self.variables.keys().copied().collect();
            let right = closest(name, known);
            let message = right.map_or_else(
                || format!("la variable « ${name} » n’existe pas, ajoute-la dans vars"),
                |right| format!("« ${name} » n’existe pas, tu voulais écrire « ${right} » ?"),
            );
            let fixed = right.map(|right| text.replace(&format!("${name}"), &format!("${right}")));
            match fixed {
                Some(fixed) => self.refuse_word(node.span, &message, &fixed),
                None => self.refuse(node.span, &message, None),
            }
            return None;
        }
        let expanded = self.expanded(node);
        if let Content::Text(text) = &expanded.content
            && variables(text).next().is_some()
        {
            self.refuse(node.span, "cette variable tourne en rond", None);
            return None;
        }
        Some(expanded)
    }

    fn follow(&mut self, name: &str, depth: usize) {
        if depth > DEEPEST_VARIABLE {
            return;
        }
        let Some(node) = self.variables.get(name) else {
            return;
        };
        let texts: Vec<&Node> = match &node.content {
            Content::List(items) => items.iter().collect(),
            _ => vec![node],
        };
        let inside: Vec<String> = texts
            .iter()
            .filter_map(|node| match &node.content {
                Content::Text(text) => Some(variables(text).map(str::to_owned)),
                _ => None,
            })
            .flatten()
            .collect();
        for name in inside {
            if self.used.insert(name.clone()) {
                self.follow(&name, depth + 1);
            }
        }
    }

    pub(super) fn expanded(&self, node: &Node) -> Node {
        let mut node = node.clone();
        for _ in 0..DEEPEST_VARIABLE {
            let Content::Text(text) = &node.content else {
                break;
            };
            let Some(name) = variables(text).next() else {
                break;
            };
            let Some(value) = self.variables.get(name) else {
                break;
            };
            let whole = text.trim() == format!("${name}");
            let content = match &value.content {
                content if whole => content.clone(),
                Content::Text(own) => Content::Text(text.replace(&format!("${name}"), own)),
                Content::Number(Some(own)) => {
                    Content::Text(text.replace(&format!("${name}"), &own.to_string()))
                }
                _ => break,
            };
            if matches!(&content, Content::Text(text) if text.len() > 200) {
                break;
            }
            node.content = content;
        }
        if let Content::List(items) = &mut node.content {
            for item in items {
                if matches!(item.content, Content::Text(_)) {
                    *item = self.expanded(item);
                }
            }
        }
        node
    }

    fn line(&mut self, node: &Node, longest: usize) -> Option<Value> {
        let Content::Text(text) = &node.content else {
            return self.wrong(node, "un texte entre guillemets", None);
        };
        if text.chars().count() > longest {
            let cut: String = text.chars().take(longest).collect();
            let message = format!("ce texte dépasse {longest} lettres");
            self.refuse_word(node.span, &message, &cut);
            return None;
        }
        if let Some(letter) = text.chars().find(|letter| !is_allowed(*letter)) {
            let clean: String = text.chars().filter(|letter| is_allowed(*letter)).collect();
            let message = format!("le signe {letter} n’est pas permis ici");
            self.refuse_word(node.span, &message, &clean);
            return None;
        }
        Some(json!(text))
    }

    fn color(&mut self, node: &Node) -> Option<Value> {
        let value = self.ink(node)?;
        let ink = value.as_str().and_then(Ink::parse)?;
        if ink.strength == 100 {
            return Some(value);
        }
        let whole = ink.with_strength(100);
        self.refuse_word(
            node.span,
            "une couleur de la palette ne peut pas être transparente",
            &whole.to_string(),
        );
        None
    }

    fn ink(&mut self, node: &Node) -> Option<Value> {
        let Content::Text(text) = &node.content else {
            return self.wrong(node, "une couleur entre guillemets", None);
        };
        if let Some(ink) = Ink::parse(text) {
            return Some(json!(ink));
        }
        self.refuse_color(node.span, text);
        None
    }

    fn inks(&mut self, node: &Node) -> Option<Value> {
        let Content::List(items) = &node.content else {
            return self.ink(node);
        };
        if items.is_empty() || items.len() > MOST_INKS {
            let message = format!("un dégradé a de 1 à {MOST_INKS} couleurs");
            self.refuse(node.span, &message, None);
            return None;
        }
        let inks: Vec<Value> = items
            .iter()
            .filter_map(|item| {
                let item = self.replaced(item)?;
                self.ink(&item)
            })
            .collect();
        match inks.as_slice() {
            _ if inks.len() < items.len() => None,
            [only] => Some(only.clone()),
            _ => Some(json!(inks)),
        }
    }

    fn number(&mut self, node: &Node, least: u16, most: u16) -> Option<Value> {
        let value = match &node.content {
            Content::Number(value) => (*value)?,
            Content::Text(text) => {
                let digits: Option<u16> = text
                    .trim_end_matches(|letter: char| !letter.is_ascii_digit())
                    .parse()
                    .ok();
                return self.wrong(
                    node,
                    "un nombre entier, sans guillemets",
                    digits.map(|value| value.clamp(least, most).to_string()),
                );
            }
            _ => return self.wrong(node, "un nombre entier, sans guillemets", None),
        };
        if (least..=most).contains(&value) {
            return Some(json!(value));
        }
        let nearest = value.clamp(least, most).to_string();
        let edit = Edit {
            span: node.span,
            text: nearest.clone(),
        };
        self.refuse(
            node.span,
            &format!("ce nombre va de {least} à {most}"),
            Some((format!("Mettre {nearest}"), edit)),
        );
        None
    }

    fn choice(&mut self, node: &Node, choices: &[(&str, &str)]) -> Option<Value> {
        let Content::Text(text) = &node.content else {
            return self.wrong(node, "un mot entre guillemets", None);
        };
        if choices.iter().any(|(name, _)| name == text) {
            return Some(json!(text));
        }
        let names: Vec<&str> = choices.iter().map(|(name, _)| *name).collect();
        if let Some(right) = closest(text, names.iter().copied()) {
            let message = format!("« {text} » n’existe pas, tu voulais écrire « {right} » ?");
            self.refuse_word(node.span, &message, right);
        } else {
            let message = format!("« {text} » n’existe pas ici, choix : {}", names.join(", "));
            self.refuse(node.span, &message, None);
        }
        None
    }

    fn words(&mut self, node: &Node, choices: &[(&str, &str)]) -> Option<Value> {
        let Content::List(items) = &node.content else {
            return self.wrong(node, "une liste entre crochets [ ]", None);
        };
        let mut words: Vec<Value> = items
            .iter()
            .filter_map(|item| self.choice(item, choices))
            .collect();
        words.dedup();
        (words.len() <= choices.len()).then(|| json!(words))
    }

    fn switch(&mut self, node: &Node) -> Option<Value> {
        match &node.content {
            Content::Switch(on) => Some(json!(on)),
            Content::Text(text) => {
                let right = matches!(text.as_str(), "true" | "oui" | "yes" | "on").to_string();
                self.wrong(node, "true ou false, sans guillemets", Some(right))
            }
            _ => self.wrong(node, "true ou false", None),
        }
    }

    fn list(&mut self, node: &Node, settings: &[Setting], most: usize) -> Option<Value> {
        let Content::List(items) = &node.content else {
            return self.wrong(node, "une liste entre crochets [ ]", None);
        };
        if let Some(extra) = items.get(most) {
            self.refuse(extra.span, &format!("{most} au maximum"), None);
            return None;
        }
        let entries: Vec<Value> = items
            .iter()
            .filter_map(|item| self.group(settings, item))
            .collect();
        Some(json!(entries))
    }

    fn wrong(&mut self, node: &Node, wanted: &str, right: Option<String>) -> Option<Value> {
        if node.content != Content::Missing {
            let fix = right.map(|text| {
                let edit = Edit {
                    span: node.span,
                    text: text.clone(),
                };
                (format!("Écrire {text}"), edit)
            });
            self.refuse(node.span, &format!("ici il faut {wanted}"), fix);
        }
        None
    }
}

pub fn variables(text: &str) -> impl Iterator<Item = &str> {
    text.split('$').skip(1).map(|rest| {
        let end = rest
            .find(|letter: char| !matches!(letter, 'a'..='z' | '0'..='9' | '-'))
            .unwrap_or(rest.len());
        &rest[..end]
    })
}
