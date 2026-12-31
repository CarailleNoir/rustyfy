use serde::de::Error;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Measure<const LEAST: u8, const MOST: u8>(u8);

impl<const LEAST: u8, const MOST: u8> Measure<LEAST, MOST> {
    pub const RANGE: (u8, u8) = (LEAST, MOST);

    pub const fn new(value: u8) -> Self {
        if value < LEAST {
            Self(LEAST)
        } else if value > MOST {
            Self(MOST)
        } else {
            Self(value)
        }
    }

    pub const fn get(self) -> u8 {
        self.0
    }
}

impl<const LEAST: u8, const MOST: u8> Serialize for Measure<LEAST, MOST> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_u8(self.0)
    }
}

impl<'de, const LEAST: u8, const MOST: u8> Deserialize<'de> for Measure<LEAST, MOST> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = u8::deserialize(deserializer)?;
        if (LEAST..=MOST).contains(&value) {
            Ok(Self(value))
        } else {
            Err(D::Error::custom(format!(
                "une taille va de {LEAST} à {MOST}"
            )))
        }
    }
}
