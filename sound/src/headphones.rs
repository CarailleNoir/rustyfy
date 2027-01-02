use serde::{Deserialize, Serialize};

use crate::filter::{Filter, Shape};

const MOST_FILTERS: usize = 20;
const LARGEST: f64 = 30.0;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Correction {
    pub name: String,
    pub filters: Vec<Filter>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Headphone {
    pub name: String,
    pub source: String,
    pub path: String,
}

pub fn catalogue(index: &str) -> Vec<Headphone> {
    index.lines().filter_map(entry).collect()
}

fn entry(line: &str) -> Option<Headphone> {
    let (name, rest) = line.strip_prefix("- [")?.split_once("](./")?;
    let (path, source) = rest.rsplit_once(") by ")?;
    Some(Headphone {
        name: name.to_owned(),
        source: source.trim().to_owned(),
        path: path.to_owned(),
    })
}

pub fn read_correction(name: &str, text: &str) -> Option<Correction> {
    let filters: Vec<Filter> = text.lines().filter_map(filter).take(MOST_FILTERS).collect();
    (!filters.is_empty()).then(|| Correction {
        name: name.to_owned(),
        filters,
    })
}

fn filter(line: &str) -> Option<Filter> {
    let words: Vec<&str> = line.split_whitespace().collect();
    if !line.trim_start().starts_with("Filter") || !words.contains(&"ON") {
        return None;
    }
    let after = |label: &str| {
        let place = words.iter().position(|word| *word == label)?;
        let number: f64 = words.get(place + 1)?.parse().ok()?;
        number.is_finite().then_some(number)
    };
    let known = |names: [&str; 2]| names.iter().any(|name| words.contains(name));
    let shape = if known(["PK", "PEQ"]) {
        Shape::Bell
    } else if known(["LSC", "LS"]) {
        Shape::LowShelf
    } else if known(["HSC", "HS"]) {
        Shape::HighShelf
    } else {
        return None;
    };
    let frequency = after("Fc").filter(|frequency| *frequency > 0.0)?;
    Some(Filter {
        shape,
        frequency,
        gain: after("Gain")?.clamp(-LARGEST, LARGEST),
        quality: after("Q").filter(|quality| *quality > 0.0).unwrap_or(0.7),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn corrections_are_read_line_by_line() {
        let text = "Preamp: -6.0 dB\r\nFilter 1: ON LSC Fc 105 Hz Gain 2.6 dB Q 0.70\r\n\
                    Filter 2: ON PK Fc 514 Hz Gain -4.4 dB Q 0.68\nFilter 3: OFF PK Fc 9 Hz Gain 1 dB Q 1\n\
                    Filter 4: ON HSC Fc 10000 Hz Gain -0.5 dB\nFilter 5: ON PK Fc x Hz Gain 1 dB Q 1";
        let filters = read_correction("Casque", text)
            .map(|correction| correction.filters)
            .unwrap_or_default();
        assert_eq!(filters.len(), 3);
        assert_eq!(filters[0].shape, Shape::LowShelf);
        assert_eq!(filters[1], Filter::bell(514.0, -4.4, 0.68));
        assert_eq!(filters[2].shape, Shape::HighShelf);
        assert_eq!(read_correction("Casque", "404: Not Found"), None);
    }

    #[test]
    fn the_index_names_every_headphone() {
        let index = "# Index\n- [A (ANC On)](./x/in-ear/A%20(ANC%20On)) by crinacle on 711\nText\n";
        let found = catalogue(index);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].name, "A (ANC On)");
        assert_eq!(found[0].path, "x/in-ear/A%20(ANC%20On)");
        assert_eq!(found[0].source, "crinacle on 711");
    }
}
