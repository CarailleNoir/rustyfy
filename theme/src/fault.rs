use std::fmt;

const CLOSE: usize = 3;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fault {
    pub line: usize,
    pub column: usize,
    pub message: String,
}

impl From<serde_json::Error> for Fault {
    fn from(error: serde_json::Error) -> Self {
        let full = error.to_string();
        let place = format!(" at line {} column {}", error.line(), error.column());
        Self {
            line: error.line(),
            column: error.column(),
            message: translated(full.strip_suffix(&place).unwrap_or(&full)),
        }
    }
}

impl fmt::Display for Fault {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.line == 0 {
            formatter.write_str(&self.message)
        } else {
            write!(formatter, "ligne {} : {}", self.line, self.message)
        }
    }
}

fn translated(message: &str) -> String {
    let mut quoted = message.split('`').skip(1).step_by(2);
    if message.starts_with("unknown field") || message.starts_with("unknown variant") {
        let wrong = quoted.next().unwrap_or_default();
        let known: Vec<&str> = quoted.collect();
        return match closest(wrong, &known) {
            Some(right) => format!("« {wrong} » n’existe pas, tu voulais écrire « {right} » ?"),
            None if known.is_empty() => format!("« {wrong} » n’existe pas ici"),
            None => format!("« {wrong} » n’existe pas ici, choix : {}", known.join(", ")),
        };
    }
    if message.starts_with("missing field") {
        return format!("il manque « {} »", quoted.next().unwrap_or_default());
    }
    if message.starts_with("duplicate field") {
        let twice = quoted.next().unwrap_or_default();
        return format!("« {twice} » est écrit deux fois");
    }
    if message.starts_with("invalid type") || message.starts_with("invalid value") {
        return wrong_type(message);
    }
    if message.starts_with("EOF") {
        return "le fichier s’arrête trop tôt, il manque une accolade } à la fin".to_owned();
    }
    let known = [
        (
            "expected `,` or `}`",
            "il manque une virgule ou une accolade }",
        ),
        (
            "expected `,` or `]`",
            "il manque une virgule ou un crochet ]",
        ),
        ("expected `:`", "il manque les deux-points :"),
        ("trailing comma", "il y a une virgule en trop"),
        (
            "trailing characters",
            "il y a du texte en trop après la dernière accolade",
        ),
        (
            "key must be a string",
            "le nom du réglage doit être entre guillemets",
        ),
        (
            "expected value",
            "il manque une valeur, ou des guillemets autour",
        ),
        (
            "control character",
            "il manque un guillemet à la fin du texte",
        ),
        ("invalid escape", "la barre \\ n’est pas permise ici"),
        ("invalid number", "ce nombre est mal écrit"),
    ];
    known
        .iter()
        .find(|(english, _)| message.contains(english))
        .map_or_else(|| message.to_owned(), |(_, french)| (*french).to_owned())
}

fn wrong_type(message: &str) -> String {
    let wanted = message.rsplit("expected ").next().unwrap_or_default();
    let wanted = match wanted {
        "u16" | "u8" => "un nombre entier, sans guillemets",
        "a string" => "un texte entre guillemets",
        "a boolean" => "true ou false",
        "a sequence" => "une liste entre crochets [ ]",
        other if other.starts_with("struct") => "un groupe entre accolades { }",
        other => other,
    };
    format!("ici il faut {wanted}")
}

fn closest<'a>(wrong: &str, known: &[&'a str]) -> Option<&'a str> {
    known
        .iter()
        .map(|right| (distance(wrong, right), *right))
        .filter(|(gap, right)| *gap <= CLOSE && *gap < right.len())
        .min_by_key(|(gap, _)| *gap)
        .map(|(_, right)| right)
}

fn distance(one: &str, two: &str) -> usize {
    let two: Vec<char> = two.chars().collect();
    let mut row: Vec<usize> = (0..=two.len()).collect();
    for (line, letter) in one.chars().enumerate() {
        let mut corner = line;
        let mut left = line + 1;
        for (cell, other) in row.iter_mut().skip(1).zip(&two) {
            let above = *cell;
            let swapped = corner + usize::from(letter != *other);
            left = swapped.min(above + 1).min(left + 1);
            corner = above;
            *cell = left;
        }
        if let Some(first) = row.first_mut() {
            *first = line + 1;
        }
    }
    row.last().copied().unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Theme, ThemeError};

    fn complaint(text: &str) -> String {
        match Theme::parse(text) {
            Err(ThemeError::Format(fault)) => fault.to_string(),
            other => format!("{other:?}"),
        }
    }

    #[test]
    fn mistakes_are_explained_with_their_line() {
        assert_eq!(
            complaint("{\n\"name\":\"a\",\n\"colors\":{\"accnt\":\"#ffffff\"}}"),
            "ligne 3 : « accnt » n’existe pas, tu voulais écrire « accent » ?"
        );
        assert_eq!(
            complaint("{\"name\":\"a\"\n\"font\":\"\"}"),
            "ligne 2 : il manque une virgule ou une accolade }"
        );
        assert_eq!(
            complaint(r#"{"name":"a","shape":{"gap":"8"}}"#),
            "ligne 1 : ici il faut un nombre entier, sans guillemets"
        );
        assert_eq!(complaint("{}"), "ligne 1 : il manque « name »");
        assert_eq!(
            complaint(r#"{"name":"a","zones":{"all":{"blur":900}}}"#),
            "ligne 1 : ce nombre va de 0 à 80"
        );
        assert_eq!(
            complaint(r#"{"name":"a","backdrop":{"source":"covr"}}"#),
            "ligne 1 : « covr » n’existe pas, tu voulais écrire « cover » ?"
        );
    }

    #[test]
    fn distances_count_the_wrong_letters() {
        assert_eq!(distance("blur", "blur"), 0);
        assert_eq!(distance("blr", "blur"), 1);
        assert_eq!(distance("", "abc"), 3);
    }
}
