use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;

use crate::Theme;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Catalogue {
    #[serde(default, deserialize_with = "understood")]
    pub official: Vec<Theme>,
    #[serde(default, deserialize_with = "understood")]
    pub community: Vec<Theme>,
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
}
