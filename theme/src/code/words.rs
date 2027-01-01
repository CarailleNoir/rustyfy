const CLOSE: usize = 3;

pub fn closest<'a>(wrong: &str, known: impl IntoIterator<Item = &'a str>) -> Option<&'a str> {
    let wrong = wrong.to_lowercase();
    let most = CLOSE.min(wrong.chars().count().div_ceil(2));
    known
        .into_iter()
        .map(|right| (distance(&wrong, right), right))
        .filter(|(gap, right)| *gap <= most && *gap < right.len())
        .min_by_key(|(gap, _)| *gap)
        .map(|(_, right)| right)
}

pub fn fold(text: &str) -> String {
    text.chars()
        .flat_map(char::to_lowercase)
        .map(|letter| match letter {
            'à' | 'â' | 'ä' => 'a',
            'ç' => 'c',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'î' | 'ï' => 'i',
            'ô' | 'ö' => 'o',
            'ù' | 'û' | 'ü' => 'u',
            '’' => '\'',
            other => other,
        })
        .collect()
}

pub fn resemblance(sought: &str, name: &str) -> Option<usize> {
    if sought.is_empty() {
        return Some(0);
    }
    if name.starts_with(sought) {
        return Some(0);
    }
    if name
        .split(|letter: char| !letter.is_alphanumeric())
        .any(|word| word.starts_with(sought))
    {
        return Some(1);
    }
    if name.contains(sought) {
        return Some(2);
    }
    let mut letters = name.chars();
    let scattered = sought
        .chars()
        .all(|wanted| letters.any(|letter| letter == wanted));
    (scattered && sought.len() > 1).then_some(4)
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

    #[test]
    fn distances_count_the_wrong_letters() {
        assert_eq!(distance("blur", "blur"), 0);
        assert_eq!(distance("blr", "blur"), 1);
        assert_eq!(distance("", "abc"), 3);
        assert_eq!(closest("accnt", ["text", "accent"]), Some("accent"));
        assert_eq!(closest("zz", ["text", "accent"]), None);
    }

    #[test]
    fn a_start_beats_a_middle() {
        assert_eq!(resemblance("bl", "blur"), Some(0));
        assert_eq!(resemblance("fill", "border-fill"), Some(1));
        assert_eq!(resemblance("bf", "border-fill"), Some(4));
        assert_eq!(resemblance("xyz", "border-fill"), None);
    }
}
