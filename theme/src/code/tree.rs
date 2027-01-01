use super::lexer::{Kind, Span, Token};
use super::{Edit, Fix, Problem};

const DEEPEST: usize = 12;

#[derive(Clone, Debug, PartialEq)]
pub enum Content {
    Group(Vec<Entry>),
    List(Vec<Node>),
    Text(String),
    Number(Option<u16>),
    Switch(bool),
    Missing,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Node {
    pub content: Content,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub key: String,
    pub key_span: Span,
    pub value: Node,
}

pub struct Parser<'a> {
    text: &'a str,
    tokens: Vec<Token>,
    next: usize,
    last: usize,
    pub problems: Vec<Problem>,
}

impl Node {
    pub fn entries(&self) -> &[Entry] {
        match &self.content {
            Content::Group(entries) => entries,
            _ => &[],
        }
    }

    pub fn entry(&self, key: &str) -> Option<&Entry> {
        self.entries().iter().find(|entry| entry.key == key)
    }

    pub fn at(&self, path: &[&str]) -> Option<&Self> {
        path.iter().try_fold(self, |node, key| {
            if let Content::List(items) = &node.content {
                return items.get(key.parse::<usize>().ok()?);
            }
            node.entry(key).map(|entry| &entry.value)
        })
    }
}

impl<'a> Parser<'a> {
    pub fn new(text: &'a str, tokens: &[Token]) -> Self {
        Self {
            text,
            tokens: tokens
                .iter()
                .filter(|token| token.kind != Kind::Comment)
                .copied()
                .collect(),
            next: 0,
            last: 0,
            problems: Vec::new(),
        }
    }

    pub fn read(mut self) -> (Node, Vec<Problem>) {
        let root = if self.peek() == Some(Kind::Open) {
            self.value(0)
        } else {
            let start = self.tokens.first().map_or(0, |token| token.span.start);
            self.complain(
                Span::new(start, start),
                "un thème commence par une accolade {",
                Some(("Ajouter {", Span::new(start, start), "{\n".to_owned())),
            );
            self.group(start, 0)
        };
        if let Some(token) = self.tokens.get(self.next).copied() {
            self.complain(
                Span::new(token.span.start, self.text.trim_end().len()),
                "il y a du texte en trop après la dernière accolade",
                None,
            );
        }
        (root, self.problems)
    }

    fn peek(&self) -> Option<Kind> {
        self.tokens.get(self.next).map(|token| token.kind)
    }

    fn take(&mut self) -> Option<Token> {
        let token = self.tokens.get(self.next).copied()?;
        self.next += 1;
        self.last = token.span.end;
        Some(token)
    }

    fn complain(&mut self, span: Span, message: &str, fix: Option<(&str, Span, String)>) {
        self.problems.push(Problem {
            span,
            message: message.to_owned(),
            grave: true,
            fix: fix.map(|(label, span, text)| Fix {
                label: label.to_owned(),
                edit: Edit { span, text },
            }),
        });
    }

    fn missing(&mut self, message: &str) -> Node {
        let here = Span::new(self.last, self.last);
        self.complain(here, message, None);
        Node {
            content: Content::Missing,
            span: here,
        }
    }

    fn value(&mut self, depth: usize) -> Node {
        let Some(token) = self.take() else {
            return self.missing("il manque une valeur");
        };
        let span = token.span;
        let content = match token.kind {
            Kind::Open | Kind::OpenList if depth > DEEPEST => {
                self.complain(span, "trop de groupes les uns dans les autres", None);
                self.next = self.tokens.len();
                Content::Missing
            }
            Kind::Open => return self.group(span.start, depth + 1),
            Kind::OpenList => return self.list(span.start, depth + 1),
            Kind::Text => Content::Text(spoken(span.of(self.text))),
            Kind::Unclosed => {
                self.close_text(span);
                Content::Text(span.of(self.text)[1..].trim_end().to_owned())
            }
            Kind::Number => self.number(span),
            Kind::Word => self.word(span),
            _ => {
                self.next -= 1;
                self.last = span.start;
                return self.missing("il manque une valeur");
            }
        };
        Node { content, span }
    }

    fn close_text(&mut self, span: Span) {
        let written = span.of(self.text);
        let end = span.start + written.trim_end_matches([',', ' ', '\t']).len();
        self.complain(
            span,
            "il manque un guillemet à la fin du texte",
            Some(("Fermer le guillemet", Span::new(end, end), "\"".to_owned())),
        );
    }

    fn number(&mut self, span: Span) -> Content {
        let written = span.of(self.text);
        let value = written.parse::<u16>().ok();
        if value.is_none() {
            let rounded = written
                .trim_start_matches('-')
                .split(|letter: char| !letter.is_ascii_digit())
                .next()
                .filter(|digits| !digits.is_empty() && digits.len() < 5)
                .map(str::to_owned);
            self.complain(
                span,
                "ici il faut un nombre entier, sans virgule ni signe",
                rounded.map(|digits| ("Garder le nombre", span, digits)),
            );
        }
        Content::Number(value)
    }

    fn word(&mut self, span: Span) -> Content {
        match span.of(self.text) {
            "true" => Content::Switch(true),
            "false" => Content::Switch(false),
            word => {
                let quoted = format!("\"{word}\"");
                self.complain(
                    span,
                    "il manque des guillemets autour",
                    Some(("Ajouter les guillemets", span, quoted)),
                );
                Content::Text(word.to_owned())
            }
        }
    }

    fn group(&mut self, start: usize, depth: usize) -> Node {
        let mut entries = Vec::new();
        loop {
            match self.peek() {
                None => {
                    self.unfinished(start, "il manque une accolade }", "\n}");
                    break;
                }
                Some(Kind::Close) => {
                    self.take();
                    break;
                }
                Some(Kind::Text | Kind::Unclosed | Kind::Word) => {
                    let entry = self.entry(depth);
                    entries.push(entry);
                    self.separate(Kind::Close);
                }
                Some(Kind::CloseList) if depth > 1 => {
                    self.unfinished(start, "il manque une accolade }", "}");
                    break;
                }
                Some(_) => self.skip(),
            }
        }
        Node {
            content: Content::Group(entries),
            span: Span::new(start, self.last),
        }
    }

    fn list(&mut self, start: usize, depth: usize) -> Node {
        let mut items = Vec::new();
        loop {
            match self.peek() {
                None | Some(Kind::Close) => {
                    self.unfinished(start, "il manque un crochet ]", "]");
                    break;
                }
                Some(Kind::CloseList) => {
                    self.take();
                    break;
                }
                Some(Kind::Comma | Kind::Colon | Kind::Stray | Kind::Comment) => self.skip(),
                Some(_) => {
                    items.push(self.value(depth));
                    if self.peek() == Some(Kind::Colon) {
                        self.unfinished(start, "il manque un crochet ]", "]");
                        break;
                    }
                    self.separate(Kind::CloseList);
                }
            }
        }
        Node {
            content: Content::List(items),
            span: Span::new(start, self.last),
        }
    }

    fn unfinished(&mut self, start: usize, message: &str, ending: &str) {
        let end = self.last;
        let opening = Span::new(start, (start + 1).min(self.text.len()));
        self.complain(
            opening,
            message,
            Some(("Fermer", Span::new(end, end), ending.to_owned())),
        );
    }

    fn skip(&mut self) {
        if let Some(token) = self.take() {
            let message = match token.kind {
                Kind::Comma => "il y a une virgule en trop",
                _ => "ce signe est en trop",
            };
            self.complain(
                token.span,
                message,
                Some(("Enlever", token.span, String::new())),
            );
        }
    }

    fn separate(&mut self, close: Kind) {
        match self.peek() {
            Some(Kind::Comma) => {
                self.take();
            }
            None | Some(Kind::Close | Kind::CloseList) => {}
            Some(_) => {
                let end = self.last;
                let message = if close == Kind::Close {
                    "il manque une virgule ou une accolade }"
                } else {
                    "il manque une virgule ou un crochet ]"
                };
                self.complain(
                    Span::new(end.saturating_sub(1), end),
                    message,
                    Some(("Ajouter la virgule", Span::new(end, end), ",".to_owned())),
                );
            }
        }
    }

    fn entry(&mut self, depth: usize) -> Entry {
        let Some(token) = self.take() else {
            return Entry {
                key: String::new(),
                key_span: Span::default(),
                value: self.missing("il manque une valeur"),
            };
        };
        let key_span = token.span;
        let written = key_span.of(self.text);
        let key = match token.kind {
            Kind::Text => spoken(written),
            Kind::Unclosed => {
                self.close_text(key_span);
                written[1..].trim_end().to_owned()
            }
            _ => {
                self.complain(
                    key_span,
                    "le nom du réglage doit être entre guillemets",
                    Some(("Ajouter les guillemets", key_span, format!("\"{written}\""))),
                );
                written.to_owned()
            }
        };
        let value = match self.peek() {
            Some(Kind::Colon) => {
                self.take();
                self.value(depth)
            }
            Some(Kind::Comma | Kind::Close) | None => {
                self.missing("il manque les deux-points : et une valeur")
            }
            Some(_) => {
                let end = self.last;
                self.complain(
                    key_span,
                    "il manque les deux-points :",
                    Some(("Ajouter :", Span::new(end, end), ":".to_owned())),
                );
                self.value(depth)
            }
        };
        Entry {
            key,
            key_span,
            value,
        }
    }
}

fn spoken(quoted: &str) -> String {
    serde_json::from_str(quoted).unwrap_or_else(|_| quoted.trim_matches('"').to_owned())
}
