#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Span {
    pub start: usize,
    pub end: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Open,
    Close,
    OpenList,
    CloseList,
    Colon,
    Comma,
    Text,
    Unclosed,
    Number,
    Word,
    Comment,
    Stray,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Token {
    pub kind: Kind,
    pub span: Span,
}

impl Span {
    pub const fn new(start: usize, end: usize) -> Self {
        Self { start, end }
    }

    pub const fn holds(self, place: usize) -> bool {
        self.start <= place && place <= self.end
    }

    pub fn of(self, text: &str) -> &str {
        text.get(self.start..self.end).unwrap_or_default()
    }

    #[must_use]
    pub const fn inside(self) -> Self {
        Self::new(self.start + 1, self.end - 1)
    }
}

pub fn lex(text: &str) -> Vec<Token> {
    let mut tokens = Vec::new();
    let mut place = 0;
    while let Some(first) = text.get(place..).and_then(|rest| rest.chars().next()) {
        let rest = &text[place..];
        let (kind, length) = match first {
            letter if letter.is_whitespace() || letter == '\u{feff}' => {
                place += letter.len_utf8();
                continue;
            }
            '{' => (Kind::Open, 1),
            '}' => (Kind::Close, 1),
            '[' => (Kind::OpenList, 1),
            ']' => (Kind::CloseList, 1),
            ':' => (Kind::Colon, 1),
            ',' => (Kind::Comma, 1),
            '"' => quoted(rest),
            '/' if rest.starts_with("//") => (Kind::Comment, rest.find('\n').unwrap_or(rest.len())),
            '/' if rest.starts_with("/*") => (
                Kind::Comment,
                rest.find("*/").map_or(rest.len(), |end| end + 2),
            ),
            letter if letter.is_ascii_digit() || letter == '-' => (
                Kind::Number,
                run(rest, |letter| {
                    letter.is_ascii_alphanumeric() || matches!(letter, '-' | '.' | '+' | '%')
                }),
            ),
            letter if letter.is_alphanumeric() || matches!(letter, '#' | '$' | '_') => (
                Kind::Word,
                run(rest, |letter| {
                    letter.is_alphanumeric() || matches!(letter, '#' | '$' | '_' | '-' | '%')
                }),
            ),
            letter => (Kind::Stray, letter.len_utf8()),
        };
        tokens.push(Token {
            kind,
            span: Span::new(place, place + length),
        });
        place += length;
    }
    tokens
}

fn run(text: &str, belongs: impl Fn(char) -> bool) -> usize {
    text.find(|letter| !belongs(letter)).unwrap_or(text.len())
}

fn quoted(text: &str) -> (Kind, usize) {
    let mut escaped = false;
    for (place, letter) in text.char_indices().skip(1) {
        match letter {
            '\n' | '\r' => return (Kind::Unclosed, place),
            _ if escaped => escaped = false,
            '\\' => escaped = true,
            '"' => return (Kind::Text, place + 1),
            _ => {}
        }
    }
    (Kind::Unclosed, text.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_word_is_found_with_its_place() {
        let text = "{ // un\n \"a\": [1, true], \"é";
        let kinds: Vec<Kind> = lex(text).iter().map(|token| token.kind).collect();
        assert_eq!(
            kinds,
            [
                Kind::Open,
                Kind::Comment,
                Kind::Text,
                Kind::Colon,
                Kind::OpenList,
                Kind::Number,
                Kind::Comma,
                Kind::Word,
                Kind::CloseList,
                Kind::Comma,
                Kind::Unclosed,
            ]
        );
        assert_eq!(lex(text)[2].span.of(text), "\"a\"");
    }
}
