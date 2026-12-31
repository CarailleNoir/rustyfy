use std::fmt::Write;

use crate::reference::{CHAPTERS, Chapter, LIGHT, Setting};

const COURSE: &str = include_str!("guide.md");
const PLACE: &str = "<!-- reference -->";

pub struct Example {
    pub title: &'static str,
    pub code: &'static str,
}

pub fn examples() -> Vec<Example> {
    COURSE
        .split("\n## ")
        .filter_map(|section| {
            let (title, body) = section.split_once('\n')?;
            let (_, code) = body.split_once("```json\n")?;
            let (code, _) = code.split_once("```")?;
            Some(Example { title, code })
        })
        .collect()
}

pub fn page() -> String {
    let mut reference = String::new();
    for chapter in CHAPTERS {
        describe(&mut reference, chapter);
        if chapter.key == "backdrop" {
            reference.push_str("\nChaque lumière de `lights` :\n\n");
            table(&mut reference, LIGHT);
        }
    }
    COURSE.replace(PLACE, reference.trim())
}

fn describe(page: &mut String, chapter: &Chapter) {
    let name = if chapter.key.is_empty() {
        String::new()
    } else {
        format!(" : `{}`", chapter.key)
    };
    let _ = write!(
        page,
        "\n### {}{name}\n\n{}\n\n",
        chapter.title, chapter.about
    );
    if !chapter.members.is_empty() {
        page.push_str("| Nom | Ce que c'est |\n|---|---|\n");
        for (key, about) in chapter.members {
            let _ = writeln!(page, "| `{key}` | {about} |");
        }
        page.push_str("\nRéglages possibles dans chacun :\n\n");
    }
    table(page, chapter.settings);
}

fn table(page: &mut String, settings: &[Setting]) {
    page.push_str("| Réglage | Valeur | De base | Effet |\n|---|---|---|---|\n");
    for setting in settings {
        let _ = writeln!(
            page,
            "| `{}` | {} | {} | {} |",
            setting.key,
            setting.kind.label(),
            setting.usual,
            setting.about
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Theme, ThemeError};

    #[test]
    fn every_example_of_the_guide_is_a_valid_theme() -> Result<(), ThemeError> {
        let page = page();
        let examples: Vec<&str> = page
            .split("```json")
            .skip(1)
            .filter_map(|part| part.split("```").next())
            .collect();
        assert!(examples.len() >= 4);
        assert_eq!(super::examples().len(), examples.len());
        for example in examples {
            Theme::parse(example)?.review()?;
        }
        Ok(())
    }

    #[test]
    fn the_reference_is_inside_the_guide() {
        let page = page();
        assert!(!page.contains(PLACE));
        assert!(page.contains("`refraction`"));
    }
}
