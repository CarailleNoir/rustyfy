use std::collections::BTreeMap;

use super::lexer::{Kind, Token, lex};
use crate::{Color, Ink, Palette, RECIPES, Tone};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tint {
    Group,
    Key,
    Text,
    Color,
    Variable,
    Function,
    Number,
    Word,
    Sign,
    Note,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Run {
    pub column: usize,
    pub text: String,
    pub tint: Tint,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Ground {
    pub runs: Vec<Run>,
    pub shades: Vec<Color>,
    pub indent: usize,
    pub start: usize,
}

pub fn paint(text: &str, palette: &Palette) -> Vec<Ground> {
    let mut lines: Vec<Ground> = Vec::new();
    let mut start = 0;
    for row in text.split('\n') {
        lines.push(Ground {
            indent: row.len() - row.trim_start_matches(' ').len(),
            start,
            ..Ground::default()
        });
        start += row.len() + 1;
    }
    let tokens = lex(text);
    let variables = variables(text, &tokens);
    let mut line = 0;
    for (index, token) in tokens.iter().enumerate() {
        while lines
            .get(line + 1)
            .is_some_and(|next| next.start <= token.span.start)
        {
            line += 1;
        }
        let tint = tint(text, &tokens, index);
        let mut place = token.span.start;
        for (offset, row) in token.span.of(text).split('\n').enumerate() {
            let Some(ground) = lines.get_mut(line + offset) else {
                break;
            };
            let begin = ground.start;
            let column = text
                .get(begin..place.max(begin))
                .map_or(0, |before| before.chars().count());
            ground.runs.push(Run {
                column,
                text: row.trim_end().to_owned(),
                tint,
            });
            place += row.len() + 1;
        }
        if matches!(tint, Tint::Color | Tint::Variable | Tint::Function)
            && let Some(ground) = lines.get_mut(line)
        {
            let written = token.span.of(text).trim_matches('"');
            let spoken = replaced(written, &variables);
            if let Some(ink) = Ink::parse(&spoken) {
                let behind = palette.colors.panel;
                ground
                    .shades
                    .push(palette.paint(ink).over(behind, ink.opacity()));
            }
        }
    }
    lines
}

fn variables<'a>(text: &'a str, tokens: &[Token]) -> BTreeMap<&'a str, &'a str> {
    let words: Vec<&Token> = tokens
        .iter()
        .filter(|token| token.kind != Kind::Comment)
        .collect();
    let start = words
        .iter()
        .position(|token| token.span.of(text) == "\"vars\"");
    let Some(start) = start else {
        return BTreeMap::new();
    };
    words[start + 1..]
        .iter()
        .take_while(|token| token.kind != Kind::Close)
        .filter(|token| token.kind == Kind::Text)
        .map(|token| token.span.of(text).trim_matches('"'))
        .collect::<Vec<_>>()
        .chunks_exact(2)
        .filter_map(|pair| Some((*pair.first()?, *pair.get(1)?)))
        .collect()
}

fn replaced(written: &str, variables: &BTreeMap<&str, &str>) -> String {
    let mut text = written.to_owned();
    for _ in 0..3 {
        if !text.contains('$') {
            break;
        }
        for (name, value) in variables.iter().rev() {
            text = text.replace(&format!("${name}"), value);
        }
    }
    text
}

fn tint(text: &str, tokens: &[Token], index: usize) -> Tint {
    let Some(token) = tokens.get(index) else {
        return Tint::Sign;
    };
    let after = tokens
        .get(index + 1..)
        .unwrap_or_default()
        .iter()
        .filter(|token| token.kind != Kind::Comment)
        .map(|token| token.kind)
        .take(2)
        .collect::<Vec<_>>();
    match token.kind {
        Kind::Comment => Tint::Note,
        Kind::Number => Tint::Number,
        Kind::Word => Tint::Word,
        Kind::Text | Kind::Unclosed if after.first() == Some(&Kind::Colon) => {
            if after.get(1) == Some(&Kind::Open) {
                Tint::Group
            } else {
                Tint::Key
            }
        }
        Kind::Text | Kind::Unclosed => value_tint(token.span.of(text).trim_matches('"')),
        _ => Tint::Sign,
    }
}

fn value_tint(written: &str) -> Tint {
    let first = written.split([' ', '(']).next().unwrap_or_default();
    if written.contains('(') && RECIPES.iter().any(|recipe| recipe.name == first) {
        Tint::Function
    } else if written.starts_with('$') {
        Tint::Variable
    } else if written.starts_with('#') || Tone::parse(first).is_some() {
        Tint::Color
    } else {
        Tint::Text
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Theme;

    #[test]
    fn every_line_gets_its_colors() {
        let text = "{\n  \"vars\": { \"a\": \"#ff0000\" }, // é\n  \"b\": \"$a\"\n}";
        let lines = paint(text, &Theme::default().still());
        assert_eq!(lines.len(), 4);
        assert_eq!(lines[1].shades, [Color(0xff_00_00)]);
        assert_eq!(lines[2].shades, [Color(0xff_00_00)]);
        assert_eq!(lines[1].runs[0].tint, Tint::Group);
        assert_eq!(lines[1].runs.last().map(|run| run.tint), Some(Tint::Note));
        assert_eq!(lines[2].runs[0].column, 2);
        assert_eq!(lines[2].indent, 2);
    }
}
