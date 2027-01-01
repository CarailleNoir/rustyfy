use super::edit::{STEP, indent};
use super::lexer::{Kind, lex};

const NOTE: &str = "//";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Hand {
    pub text: String,
    pub anchor: usize,
    pub caret: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    Up,
    Down,
}

impl Hand {
    pub fn new(text: impl Into<String>, caret: usize) -> Self {
        Self::selecting(text, caret, caret)
    }

    pub fn selecting(text: impl Into<String>, anchor: usize, caret: usize) -> Self {
        let text = text.into();
        let inside = |place: usize| {
            let mut place = place.min(text.len());
            while !text.is_char_boundary(place) {
                place -= 1;
            }
            place
        };
        Self {
            anchor: inside(anchor),
            caret: inside(caret),
            text,
        }
    }

    fn range(&self) -> (usize, usize) {
        (self.anchor.min(self.caret), self.anchor.max(self.caret))
    }

    fn with(&self, start: usize, end: usize, written: &str, caret: usize) -> Self {
        let text = [&self.text[..start], written, &self.text[end..]].concat();
        Self::new(text, start + caret)
    }

    fn before(&self) -> Option<char> {
        self.text[..self.range().0].chars().next_back()
    }

    fn after(&self) -> Option<char> {
        self.text[self.range().1..].chars().next()
    }

    fn is_quoted(&self) -> bool {
        let place = self.range().0;
        lex(&self.text).iter().any(|token| match token.kind {
            Kind::Text => token.span.start < place && place < token.span.end,
            Kind::Unclosed | Kind::Comment => token.span.start < place && place <= token.span.end,
            _ => false,
        })
    }

    #[must_use]
    pub fn press(&self, key: &str) -> Option<Self> {
        let mut letters = key.chars();
        let letter = letters.next().filter(|_| letters.next().is_none())?;
        let (start, end) = self.range();
        if matches!(letter, '"' | '}' | ']' | ')') && start == end && self.after() == Some(letter) {
            return Some(Self::new(self.text.clone(), end + letter.len_utf8()));
        }
        let closing = match letter {
            '"' => '"',
            '{' => '}',
            '[' => ']',
            '(' => ')',
            _ => return None,
        };
        if start != end {
            let held = &self.text[start..end];
            let hand = self.with(start, end, &format!("{letter}{held}{closing}"), 1);
            return Some(Self {
                caret: hand.caret + held.len(),
                ..hand
            });
        }
        if self.is_quoted() != (letter == '(') {
            return None;
        }
        let clear = self
            .after()
            .is_none_or(|next| next.is_whitespace() || matches!(next, ',' | '}' | ']' | ')' | '"'));
        clear.then(|| self.with(start, end, &format!("{letter}{closing}"), 1))
    }

    #[must_use]
    pub fn enter(&self) -> Self {
        let (start, end) = self.range();
        let here = indent(&self.text, start);
        let opened = matches!(self.before(), Some('{' | '['));
        if !opened {
            let line = format!("\n{here}");
            return self.with(start, end, &line, line.len());
        }
        let line = format!("\n{here}{STEP}");
        let caret = line.len();
        let closed = matches!(self.after(), Some('}' | ']'));
        let tail = if closed {
            format!("\n{here}")
        } else {
            String::new()
        };
        self.with(start, end, &(line + &tail), caret)
    }

    #[must_use]
    pub fn erase(&self) -> Option<Self> {
        let (start, end) = self.range();
        if start != end {
            return None;
        }
        let pair = (self.before()?, self.after());
        if matches!(
            pair,
            ('"', Some('"')) | ('{', Some('}')) | ('[', Some(']')) | ('(', Some(')'))
        ) {
            return Some(self.with(start - 1, end + 1, "", 0));
        }
        let line = self.line_start(start);
        let blank = &self.text[line..start];
        (blank.len() >= STEP.len() && blank.bytes().all(|byte| byte == b' '))
            .then(|| self.with(start - STEP.len(), end, "", 0))
    }

    fn line_start(&self, place: usize) -> usize {
        self.text[..place].rfind('\n').map_or(0, |end| end + 1)
    }

    fn line_end(&self, place: usize) -> usize {
        self.text[place..]
            .find('\n')
            .map_or(self.text.len(), |length| place + length)
    }

    fn lines(&self) -> (usize, usize) {
        let (start, end) = self.range();
        let end = if end > start && self.text[..end].ends_with('\n') {
            end - 1
        } else {
            end
        };
        (self.line_start(start), self.line_end(end))
    }

    fn rewrite(&self, change: impl Fn(&str) -> String) -> Self {
        let (start, end) = self.lines();
        let rows: Vec<String> = self.text[start..end].split('\n').map(change).collect();
        let written = rows.join("\n");
        if self.anchor == self.caret {
            let from_end = end - self.caret;
            let caret = written.len().saturating_sub(from_end);
            return self.with(start, end, &written, caret);
        }
        let hand = self.with(start, end, &written, 0);
        Self {
            caret: start + written.len(),
            ..hand
        }
    }

    #[must_use]
    pub fn indent(&self) -> Self {
        let (start, end) = self.range();
        if !self.text[start..end].contains('\n') {
            return self.with(start, end, STEP, STEP.len());
        }
        self.rewrite(|row| {
            if row.is_empty() {
                String::new()
            } else {
                format!("{STEP}{row}")
            }
        })
    }

    #[must_use]
    pub fn outdent(&self) -> Self {
        self.rewrite(|row| {
            row.strip_prefix(STEP)
                .unwrap_or_else(|| row.trim_start_matches(' '))
                .to_owned()
        })
    }

    #[must_use]
    pub fn comment(&self) -> Self {
        let (start, end) = self.lines();
        let noted = self.text[start..end]
            .split('\n')
            .filter(|row| !row.trim().is_empty())
            .all(|row| row.trim_start().starts_with(NOTE));
        self.rewrite(|row| {
            let words = row.trim_start();
            let margin = &row[..row.len() - words.len()];
            if words.is_empty() {
                return row.to_owned();
            }
            match words.strip_prefix(NOTE) {
                Some(bare) if noted => {
                    format!("{margin}{}", bare.strip_prefix(' ').unwrap_or(bare))
                }
                _ => format!("{margin}{NOTE} {words}"),
            }
        })
    }

    #[must_use]
    pub fn duplicate(&self) -> Self {
        let (start, end) = self.lines();
        let copy = format!("\n{}", &self.text[start..end]);
        let hand = self.with(end, end, &copy, 0);
        Self {
            anchor: self.anchor + copy.len(),
            caret: self.caret + copy.len(),
            ..hand
        }
    }

    #[must_use]
    pub fn shift(&self, way: Way) -> Option<Self> {
        let (start, end) = self.lines();
        let held = &self.text[start..end];
        let (from, to, written, moved) = match way {
            Way::Up => {
                let above = self.line_start(start.checked_sub(1)?);
                let other = &self.text[above..start - 1];
                let moved = self.caret - (start - above);
                (above, end, format!("{held}\n{other}"), moved)
            }
            Way::Down => {
                let next = (end < self.text.len()).then_some(end + 1)?;
                let below = self.line_end(next);
                let other = &self.text[next..below];
                let moved = self.caret + other.len() + 1;
                (start, below, format!("{other}\n{held}"), moved)
            }
        };
        let hand = self.with(from, to, &written, 0);
        let anchor = self.anchor + moved - self.caret;
        Some(Self {
            anchor,
            caret: moved,
            ..hand
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hand(text: &str) -> Hand {
        let caret = text.find('|').unwrap_or_default();
        Hand::new(text.replace('|', ""), caret)
    }

    fn shown(hand: &Hand) -> String {
        let mut text = hand.text.clone();
        text.insert(hand.caret, '|');
        text
    }

    fn pressed(text: &str, key: &str) -> Option<String> {
        hand(text).press(key).as_ref().map(shown)
    }

    #[test]
    fn brackets_and_quotes_come_in_pairs() {
        assert_eq!(pressed("a: |", "\""), Some("a: \"|\"".to_owned()));
        assert_eq!(pressed("a: \"|\"", "\""), Some("a: \"\"|".to_owned()));
        assert_eq!(pressed("\"ab|", "\""), None);
        assert_eq!(pressed("|", "{"), Some("{|}".to_owned()));
        assert_eq!(pressed("\"mix|\"", "("), Some("\"mix(|)\"".to_owned()));
        assert_eq!(pressed("\"a|\"", "{"), None);
        assert_eq!(pressed("|a", "{"), None);
        let held = Hand::selecting("accent", 0, 6).press("\"");
        assert_eq!(held, Some(Hand::selecting("\"accent\"", 1, 7)));
    }

    #[test]
    fn new_lines_follow_the_indentation() {
        assert_eq!(shown(&hand("  {|}").enter()), "  {\n    |\n  }");
        assert_eq!(shown(&hand("  a,|").enter()), "  a,\n  |");
    }

    #[test]
    fn erasing_removes_pairs_and_steps() {
        assert_eq!(
            hand("{|}").erase().as_ref().map(shown),
            Some("|".to_owned())
        );
        assert_eq!(
            hand("a\n    |b").erase().as_ref().map(shown),
            Some("a\n  |b".to_owned())
        );
        assert_eq!(hand("ab|").erase(), None);
    }

    #[test]
    fn lines_are_commented_moved_and_copied() {
        assert_eq!(shown(&hand("  \"a\": 1|").comment()), "  // \"a\": 1|");
        assert_eq!(shown(&hand("  // \"a\": 1|").comment()), "  \"a\": 1|");
        assert_eq!(shown(&hand("é|\nb").duplicate()), "é\né|\nb");
        let moved = hand("a\nbc|\nd").shift(Way::Up);
        assert_eq!(moved.as_ref().map(shown), Some("bc|\na\nd".to_owned()));
        let moved = hand("a|\nbc\nd").shift(Way::Down);
        assert_eq!(moved.as_ref().map(shown), Some("bc\na|\nd".to_owned()));
        assert_eq!(hand("a|").shift(Way::Down), None);
        assert_eq!(hand("a|").shift(Way::Up), None);
    }

    #[test]
    fn several_lines_move_together() {
        let all = Hand::selecting("a\nb\nc", 0, 3);
        assert_eq!(all.indent().text, "  a\n  b\nc");
        assert_eq!(all.indent().outdent().text, "a\nb\nc");
        assert_eq!(shown(&hand("a|").indent()), "a  |");
    }

    #[test]
    fn places_never_cut_a_letter() {
        assert_eq!(Hand::new("é", 1).caret, 0);
        assert_eq!(Hand::new("é", 9).caret, 2);
    }
}
