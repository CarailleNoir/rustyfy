use std::collections::BTreeMap;

use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;

use crate::Theme;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Catalogue {
    #[serde(default, deserialize_with = "understood")]
    pub official: Vec<Theme>,
    #[serde(default, deserialize_with = "understood")]
    pub community: Vec<Theme>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub sources: BTreeMap<String, String>,
}

impl Catalogue {
    pub fn source(&self, theme: &Theme) -> Option<&str> {
        let source = self.sources.get(&theme.slug())?;
        Theme::parse(source)
            .is_ok_and(|parsed| parsed == *theme)
            .then_some(source)
    }
}

fn understood<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Vec<Theme>, D::Error> {
    let entries = Vec::<Value>::deserialize(deserializer)?;
    Ok(entries
        .into_iter()
        .filter_map(|entry| Theme::parse(&entry.to_string()).ok())
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_bad_theme_does_not_hide_the_others() -> Result<(), serde_json::Error> {
        let catalogue: Catalogue = serde_json::from_str(
            r#"{"community":[{"name":"A"},{"name":"B","run":"x"},{"name":"C"}]}"#,
        )?;
        let names: Vec<&str> = catalogue
            .community
            .iter()
            .map(|theme| theme.name.as_str())
            .collect();
        assert_eq!(names, ["A", "C"]);
        Ok(())
    }

    #[test]
    fn a_source_must_be_the_theme_it_claims_to_be() -> Result<(), serde_json::Error> {
        let catalogue: Catalogue = serde_json::from_str(
            r#"{"community":[{"name":"A"},{"name":"B"}],
                "sources":{"a":"{\"name\":\"A\"} // moi","b":"{\"name\":\"X\"}"}}"#,
        )?;
        let sources: Vec<bool> = catalogue
            .community
            .iter()
            .map(|theme| catalogue.source(theme).is_some())
            .collect();
        assert_eq!(sources, [true, false]);
        Ok(())
    }
}
