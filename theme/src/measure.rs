use serde::de::Error;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Measure<const LEAST: u16, const MOST: u16>(u16);

impl<const LEAST: u16, const MOST: u16> Measure<LEAST, MOST> {
    pub const RANGE: (u16, u16) = (LEAST, MOST);

    pub const fn new(value: u16) -> Self {
        if value < LEAST {
            Self(LEAST)
        } else if value > MOST {
            Self(MOST)
        } else {
            Self(value)
        }
    }

    pub const fn get(self) -> u16 {
        self.0
    }
}

impl<const LEAST: u16, const MOST: u16> Serialize for Measure<LEAST, MOST> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_u16(self.0)
    }
}

impl<'de, const LEAST: u16, const MOST: u16> Deserialize<'de> for Measure<LEAST, MOST> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = u16::deserialize(deserializer)?;
        if (LEAST..=MOST).contains(&value) {
            Ok(Self(value))
        } else {
            Err(D::Error::custom(format!(
                "ce nombre va de {LEAST} à {MOST}"
            )))
        }
    }
}
