#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Place {
    Home,
    Entity(String),
    Search(String),
    Lyrics,
    Account,
    Profile,
    Settings,
    Themes,
    Editor,
    Guide,
    Discord,
    Listening,
    Blocked,
    Shortcuts,
    Equalizer,
    Site {
        title: &'static str,
        address: String,
    },
}

#[derive(Debug)]
pub struct History {
    places: Vec<Place>,
    position: usize,
}

impl History {
    pub fn new() -> Self {
        Self {
            places: vec![Place::Home],
            position: 0,
        }
    }

    pub fn visit(&mut self, place: Place) -> bool {
        if self.current() == &place {
            return false;
        }
        let refining = matches!(
            (self.current(), &place),
            (Place::Search(_), Place::Search(_))
        );
        self.places.truncate(self.position + 1);
        if refining {
            self.places[self.position] = place;
        } else {
            self.places.push(place);
            self.position += 1;
        }
        true
    }

    pub fn current(&self) -> &Place {
        &self.places[self.position]
    }

    pub fn back(&mut self) -> bool {
        let possible = self.can_go_back();
        self.position -= usize::from(possible);
        possible
    }

    pub fn forward(&mut self) -> bool {
        let possible = self.can_go_forward();
        self.position += usize::from(possible);
        possible
    }

    pub fn can_go_back(&self) -> bool {
        self.position > 0
    }

    pub fn can_go_forward(&self) -> bool {
        self.position + 1 < self.places.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn goes_back_and_forward() {
        let mut history = History::new();
        assert!(!history.back());
        assert!(history.visit(Place::Entity("a".to_owned())));
        assert!(!history.visit(Place::Entity("a".to_owned())));
        assert!(history.back());
        assert_eq!(history.current(), &Place::Home);
        assert!(history.forward());
        assert!(!history.forward());
    }

    #[test]
    fn typing_a_search_leaves_a_single_step() {
        let mut history = History::new();
        history.visit(Place::Search("n".to_owned()));
        history.visit(Place::Search("ninho".to_owned()));
        assert_eq!(history.current(), &Place::Search("ninho".to_owned()));
        history.back();
        assert_eq!(history.current(), &Place::Home);
    }
}
