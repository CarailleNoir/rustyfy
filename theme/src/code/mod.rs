mod check;
mod complete;
mod edit;
mod format;
mod help;
mod history;
mod keys;
mod lexer;
mod paint;
mod place;
mod snippets;
mod tree;
mod words;

use serde_json::Value;

pub use complete::{Completion, Hint, HintKind, complete, stub_of, with_snippet};
pub use edit::{change, insertion, removal, without_item};
pub use format::{format, quoted};
pub use help::{Help, help};
pub use history::History;
pub use keys::{Hand, Way};
pub use lexer::Span;
pub use paint::{Ground, Run, Tint, paint};
pub use place::{Spot, setting_at, spot};
pub use snippets::{SNIPPETS, Snippet};
pub use tree::{Content, Entry, Node};
pub use words::closest;

use crate::{Theme, ThemeError};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Edit {
    pub span: Span,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fix {
    pub label: String,
    pub edit: Edit,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Problem {
    pub span: Span,
    pub message: String,
    pub grave: bool,
    pub fix: Option<Fix>,
}

#[derive(Debug)]
pub struct Reading {
    pub root: Node,
    pub value: Value,
    pub problems: Vec<Problem>,
}

impl Edit {
    pub fn apply(&self, text: &str) -> String {
        let Span { start, end } = self.span;
        let (Some(before), Some(after)) = (text.get(..start), text.get(end..)) else {
            return text.to_owned();
        };
        [before, &self.text, after].concat()
    }
}

pub fn tree(text: &str) -> Node {
    tree::Parser::new(text, &lexer::lex(text)).read().0
}

pub fn read(text: &str) -> Reading {
    let (root, mut problems) = tree::Parser::new(text, &lexer::lex(text)).read();
    let (value, more) = check::check(text, &root);
    let broken: Vec<Span> = problems.iter().map(|problem| problem.span).collect();
    problems.extend(
        more.into_iter()
            .filter(|problem| !broken.contains(&problem.span)),
    );
    problems.sort_by_key(|problem| (!problem.grave, problem.span.start));
    Reading {
        root,
        value,
        problems,
    }
}

pub fn inspect(text: &str) -> (Option<Theme>, Vec<Problem>) {
    let mut problems = read(text).problems;
    let theme = match Theme::parse(text) {
        Ok(theme) => theme,
        Err(ThemeError::Format(_)) => return (None, problems),
        Err(error) => {
            problems.push(Problem {
                span: Span::default(),
                message: error.to_string(),
                grave: true,
                fix: None,
            });
            return (None, problems);
        }
    };
    if let Err(ThemeError::Unreadable(place)) = theme.legibility() {
        problems.push(Problem {
            span: check::blame(&tree(text), place),
            message: format!("difficile à lire : {place}"),
            grave: false,
            fix: None,
        });
    }
    (Some(theme), problems)
}

pub fn position(text: &str, place: usize) -> (usize, usize) {
    let before = text.get(..place).unwrap_or(text);
    let start = before.rfind('\n').map_or(0, |end| end + 1);
    (
        before.matches('\n').count(),
        before[start..].chars().count(),
    )
}

pub fn place(text: &str, line: usize, column: usize) -> usize {
    let start = if line == 0 {
        0
    } else {
        text.match_indices('\n')
            .nth(line - 1)
            .map_or(text.len(), |(end, _)| end + 1)
    };
    let row = text[start..].split('\n').next().unwrap_or_default();
    start
        + row
            .char_indices()
            .nth(column)
            .map_or(row.len(), |(place, _)| place)
}
