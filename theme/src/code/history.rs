use super::Hand;

const LONGEST: usize = 300;

#[derive(Debug, Default)]
pub struct History {
    past: Vec<Hand>,
    future: Vec<Hand>,
    open: bool,
}

impl History {
    pub fn record(&mut self, before: Hand, merges: bool) {
        self.future.clear();
        if merges && self.open {
            return;
        }
        self.open = merges;
        if self.past.len() >= LONGEST {
            self.past.remove(0);
        }
        self.past.push(before);
    }

    pub fn settle(&mut self) {
        self.open = false;
    }

    pub fn undo(&mut self, now: Hand) -> Option<Hand> {
        let before = self.past.pop()?;
        self.open = false;
        self.future.push(now);
        Some(before)
    }

    pub fn redo(&mut self, now: Hand) -> Option<Hand> {
        let after = self.future.pop()?;
        self.open = false;
        self.past.push(now);
        Some(after)
    }

    pub fn can_undo(&self) -> bool {
        !self.past.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.future.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hand(text: &str) -> Hand {
        Hand::new(text, text.len())
    }

    #[test]
    fn typing_is_undone_in_one_go() {
        let mut history = History::default();
        history.record(hand(""), true);
        history.record(hand("a"), true);
        history.record(hand("ab"), false);
        assert_eq!(history.undo(hand("ab\n")), Some(hand("ab")));
        assert_eq!(history.undo(hand("ab")), Some(hand("")));
        assert_eq!(history.undo(hand("")), None);
        assert_eq!(history.redo(hand("")), Some(hand("ab")));
        history.record(hand("ab"), false);
        assert!(history.can_undo() && !history.can_redo());
    }

    #[test]
    fn a_pause_starts_a_new_step() {
        let mut history = History::default();
        history.record(hand(""), true);
        history.settle();
        history.record(hand("a"), true);
        assert_eq!(history.undo(hand("ab")), Some(hand("a")));
    }
}
