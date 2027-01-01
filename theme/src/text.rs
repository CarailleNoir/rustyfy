use serde::de::Error;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

const PUNCTUATION: &str = " '’-_.,:;!?&()+«»";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Text<const LONGEST: usize>(String);

impl<const LONGEST: usize> Text<LONGEST> {
    pub fn cleaned(text: &str) -> Self {
        Self(
            text.trim_start()
                .chars()
                .filter(|&letter| is_allowed(letter))
                .take(LONGEST)
                .collect(),
        )
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn is_empty(&self) -> bool {
        self.0.trim().is_empty()
    }
}

pub fn is_allowed(letter: char) -> bool {
    letter.is_alphanumeric() || PUNCTUATION.contains(letter)
}

impl<const LONGEST: usize> Serialize for Text<LONGEST> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.0)
    }
}

impl<'de, const LONGEST: usize> Deserialize<'de> for Text<LONGEST> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        if text.chars().count() > LONGEST {
            return Err(D::Error::custom(format!(
                "un texte dépasse {LONGEST} caractères"
            )));
        }
        if let Some(letter) = text.chars().find(|&letter| !is_allowed(letter)) {
            return Err(D::Error::custom(format!("caractère interdit : {letter:?}")));
        }
        Ok(Self(text))
    }
}
