use super::lexer::{Kind, Span, Token, lex};
use crate::reference::{CHAPTERS, Chapter, Kind as Value, Member, Setting, identity};

const VARIABLES: &str = "vars";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Spot {
    pub path: Vec<String>,
    pub span: Span,
    pub typed: String,
    pub is_key: bool,
    pub follows: Option<usize>,
    pub paired: bool,
    pub needs_comma: bool,
}

pub enum Shelf {
    Root,
    Variables,
    Members(&'static [Member]),
    Settings(&'static [Setting]),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Wait {
    Key,
    Colon,
    Value,
    Comma,
}

struct Frame {
    list: bool,
    wait: Wait,
    key: String,
    index: usize,
}

pub fn spot(text: &str, caret: usize) -> Option<Spot> {
    let tokens = lex(text);
    let touched = |token: &Token| match token.kind {
        Kind::Text => token.span.start < caret && caret < token.span.end,
        Kind::Unclosed | Kind::Comment => token.span.start < caret && caret <= token.span.end,
        Kind::Number | Kind::Word => token.span.holds(caret),
        _ => false,
    };
    let current = tokens.iter().position(touched);
    let current_token = current.and_then(|index| tokens.get(index));
    if current_token.is_some_and(|token| token.kind == Kind::Comment) {
        return None;
    }
    let count = current.unwrap_or_else(|| {
        tokens
            .iter()
            .take_while(|token| token.span.end <= caret)
            .count()
    });
    let (stack, last) = walk(text, tokens.get(..count)?);
    let frame = stack.last()?;
    let next = tokens
        .get(count + usize::from(current.is_some())..)
        .unwrap_or_default()
        .iter()
        .find(|token| token.kind != Kind::Comment)
        .map(|token| token.kind);
    let is_key = !frame.list && matches!(frame.wait, Wait::Key | Wait::Comma);
    if frame.wait == Wait::Colon {
        return None;
    }
    let mut path: Vec<String> = stack
        .iter()
        .take(stack.len() - 1)
        .map(|frame| frame.key.clone())
        .collect();
    if !is_key {
        path.push(frame.key.clone());
    }
    let span = current_token.map_or(Span::new(caret, caret), |token| written(text, *token));
    let typed = text
        .get(span.start..caret)
        .unwrap_or_default()
        .trim_start_matches('"')
        .to_owned();
    Some(Spot {
        path,
        span,
        typed,
        is_key,
        follows: (frame.wait == Wait::Comma).then_some(last),
        paired: is_key && next == Some(Kind::Colon),
        needs_comma: matches!(
            next,
            Some(Kind::Text | Kind::Unclosed | Kind::Word | Kind::Number | Kind::Open)
        ),
    })
}

fn written(text: &str, token: Token) -> Span {
    if token.kind != Kind::Unclosed {
        return token.span;
    }
    let written = token.span.of(text);
    let length = written.trim_end_matches([',', ' ', '\t', ':']).len().max(1);
    Span::new(token.span.start, token.span.start + length)
}

fn walk(text: &str, tokens: &[Token]) -> (Vec<Frame>, usize) {
    let mut stack: Vec<Frame> = Vec::new();
    let mut last = 0;
    for token in tokens.iter().filter(|token| token.kind != Kind::Comment) {
        last = token.span.end;
        match token.kind {
            Kind::Open | Kind::OpenList => {
                let listed = token.kind == Kind::OpenList;
                stack.push(Frame {
                    list: listed,
                    wait: if listed { Wait::Value } else { Wait::Key },
                    key: if listed {
                        "0".to_owned()
                    } else {
                        String::new()
                    },
                    index: 0,
                });
            }
            Kind::Close | Kind::CloseList => {
                stack.pop();
                if let Some(frame) = stack.last_mut() {
                    frame.wait = Wait::Comma;
                }
            }
            Kind::Colon => {
                if let Some(frame) = stack.last_mut() {
                    frame.wait = Wait::Value;
                }
            }
            Kind::Comma => {
                if let Some(frame) = stack.last_mut() {
                    if frame.list {
                        frame.index += 1;
                        frame.key = frame.index.to_string();
                        frame.wait = Wait::Value;
                    } else {
                        frame.wait = Wait::Key;
                    }
                }
            }
            Kind::Text | Kind::Unclosed | Kind::Word | Kind::Number => {
                if let Some(frame) = stack.last_mut() {
                    if !frame.list && matches!(frame.wait, Wait::Key | Wait::Comma) {
                        token
                            .span
                            .of(text)
                            .trim_matches('"')
                            .clone_into(&mut frame.key);
                        frame.wait = Wait::Colon;
                    } else {
                        frame.wait = Wait::Comma;
                    }
                }
            }
            Kind::Stray | Kind::Comment => {}
        }
    }
    (stack, last)
}

pub fn shelf(path: &[String]) -> Option<Shelf> {
    let words: Vec<&str> = path.iter().map(String::as_str).collect();
    match words.as_slice() {
        [] => Some(Shelf::Root),
        [VARIABLES] => Some(Shelf::Variables),
        [chapter] => {
            let chapter = Chapter::named(chapter).filter(|chapter| !chapter.key.is_empty())?;
            Some(if chapter.members.is_empty() {
                Shelf::Settings(chapter.settings)
            } else {
                Shelf::Members(chapter.members)
            })
        }
        [chapter, rest @ ..] => {
            let chapter = Chapter::named(chapter)?;
            match rest {
                [member] => Some(Shelf::Settings(chapter.member(member)?.settings)),
                [list, _] => {
                    let list = chapter
                        .settings
                        .iter()
                        .find(|setting| setting.key == *list)?;
                    match list.kind {
                        Value::List(settings, _) => Some(Shelf::Settings(settings)),
                        _ => None,
                    }
                }
                _ => None,
            }
        }
    }
}

pub fn setting_at(path: &[String]) -> Option<&'static Setting> {
    let (key, parents) = path.split_last()?;
    let settings = match shelf(parents) {
        Some(Shelf::Root) => identity(),
        Some(Shelf::Settings(settings)) => settings,
        Some(Shelf::Variables | Shelf::Members(_)) => return None,
        None => return setting_at(parents),
    };
    settings
        .iter()
        .find(|setting| setting.key == key)
        .or_else(|| key.parse::<usize>().ok().and_then(|_| setting_at(parents)))
}

pub fn chapters() -> impl Iterator<Item = &'static Chapter> {
    CHAPTERS.iter().filter(|chapter| !chapter.key.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(text: &str) -> Option<Spot> {
        let caret = text.find('|')?;
        spot(&text.replace('|', ""), caret)
    }

    fn path(text: &str) -> String {
        at(text).map_or_else(
            || "nowhere".to_owned(),
            |spot| {
                let kind = if spot.is_key { "key" } else { "value" };
                format!("{kind} {}:{}", spot.path.join("."), spot.typed)
            },
        )
    }

    #[test]
    fn the_caret_knows_where_it_is() {
        assert_eq!(path("{ | }"), "key :");
        assert_eq!(path("{ \"col|\" }"), "key :col");
        assert_eq!(path("{ \"colors\": { \"acc| } }"), "key colors:acc");
        assert_eq!(
            path("{ \"colors\": { \"accent\": \"#ff|\" } }"),
            "value colors.accent:#ff"
        );
        assert_eq!(path("{ \"colors\": | }"), "value colors:");
        assert_eq!(
            path("{ \"backdrop\": { \"lights\": [{}, { \"x\": 1|2 }] } }"),
            "value backdrop.lights.1.x:1"
        );
        assert_eq!(
            path("{ \"backdrop\": { \"fill\": [\"accent\", \"|\"] } }"),
            "value backdrop.fill.1:"
        );
        assert_eq!(path("{ \"a\" | }"), "nowhere");
        assert_eq!(path("{ // no|te\n }"), "nowhere");
        assert_eq!(path("|"), "nowhere");
    }

    #[test]
    fn paths_lead_to_their_setting() {
        let key = |path: &str| {
            let path: Vec<String> = path.split('.').map(str::to_owned).collect();
            setting_at(&path).map(|setting| setting.key)
        };
        assert_eq!(key("font"), Some("font"));
        assert_eq!(key("zones.all.blur"), Some("blur"));
        assert_eq!(key("backdrop.lights.2.size"), Some("size"));
        assert_eq!(key("backdrop.fill.1"), Some("fill"));
        assert_eq!(key("zones.all.fill.1"), Some("fill"));
        assert_eq!(key("zones.all"), None);
        assert_eq!(key("vars.glow"), None);
    }
}
