use std::fmt::Write;

use crate::RECIPES;
use crate::reference::{CHAPTERS, Chapter, FIGURE, LIGHT, Setting};

const COURSE: &str = include_str!("guide.md");
const PLACE: &str = "<!-- reference -->";
const FUNCTIONS: &str = "<!-- recipes -->";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Block {
    Title(String),
    Heading(String),
    Text(String),
    Point(String, String),
    Row(String, String),
    Code(String),
}

pub fn page() -> String {
    let mut reference = String::new();
    for chapter in CHAPTERS {
        describe(&mut reference, chapter);
        if chapter.key == "backdrop" {
            reference.push_str("\nChaque lumière de `lights` :\n\n");
            table(&mut reference, LIGHT);
            reference.push_str("\nChaque forme de `shapes` :\n\n");
            table(&mut reference, FIGURE);
        }
    }
    COURSE
        .replace(FUNCTIONS, functions().trim())
        .replace(PLACE, reference.trim())
}

pub fn course() -> Vec<Block> {
    let text = COURSE
        .replace(FUNCTIONS, functions().trim())
        .replace(PLACE, "");
    let text = text
        .split_once("\n## Tous les réglages")
        .map_or(text.as_str(), |(course, _)| course)
        .to_owned();
    let mut blocks = Vec::new();
    let mut lines = text.lines().skip(1).peekable();
    while let Some(line) = lines.next() {
        if line.starts_with("```") {
            let code: Vec<&str> = lines
                .by_ref()
                .take_while(|line| !line.starts_with("```"))
                .collect();
            blocks.push(Block::Code(code.join("\n")));
        } else if let Some(title) = line.strip_prefix("## ") {
            blocks.push(Block::Title(title.to_owned()));
        } else if let Some(title) = line.strip_prefix("### ") {
            blocks.push(Block::Heading(title.to_owned()));
        } else if let Some(point) = line.strip_prefix("- ") {
            blocks.push(Block::Point("•".to_owned(), plain(point)));
        } else if let Some((number, step)) = numbered(line) {
            blocks.push(Block::Point(number.to_owned(), plain(step)));
        } else if let Some(row) = line.strip_prefix("| ") {
            let heads = lines.peek().is_some_and(|next| next.starts_with("|---"));
            let (left, right) = row
                .trim_end_matches(" |")
                .split_once(" | ")
                .unwrap_or((row, ""));
            if !heads {
                blocks.push(Block::Row(plain(left), plain(right)));
            }
        } else if !line.is_empty() && !line.starts_with("|-") {
            blocks.push(Block::Text(plain(line)));
        }
    }
    blocks
}

fn numbered(line: &str) -> Option<(&str, &str)> {
    let (number, rest) = line.split_once(". ")?;
    (number.len() == 1 && number.bytes().all(|byte| byte.is_ascii_digit()))
        .then_some((number, rest))
}

fn plain(text: &str) -> String {
    text.replace("**", "").replace('`', "")
}

fn functions() -> String {
    let mut page = String::from("| Fonction | Résultat |\n|---|---|\n");
    for recipe in RECIPES {
        let _ = writeln!(page, "| `\"{}\"` | {} |", recipe.shape, recipe.about);
    }
    page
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
    if chapter.members.is_empty() {
        table(page, chapter.settings);
        return;
    }
    for members in chapter.families() {
        let Some(first) = members.first() else {
            continue;
        };
        page.push_str("| Nom | Ce que c'est |\n|---|---|\n");
        for member in &members {
            let _ = writeln!(page, "| `{}` | {} |", member.key, member.label);
        }
        page.push_str("\nRéglages possibles :\n\n");
        table(page, first.settings);
        page.push('\n');
    }
}

fn table(page: &mut String, settings: &[Setting]) {
    use crate::reference::Kind;
    page.push_str("| Réglage | Valeur | De base | Effet |\n|---|---|---|---|\n");
    for setting in settings {
        let about = match setting.kind {
            Kind::Choice(choices) | Kind::Words(choices) => {
                let choices: Vec<String> = choices
                    .iter()
                    .map(|(name, about)| format!("`{name}` : {about}"))
                    .collect();
                format!(
                    "**{}**. {}.<br>{}",
                    setting.label,
                    setting.about,
                    choices.join("<br>")
                )
            }
            _ => format!("**{}**. {}", setting.label, setting.about),
        };
        let values = match setting.kind {
            Kind::Choice(_) => "un de ces mots".to_owned(),
            Kind::Words(_) => "une liste de ces mots".to_owned(),
            kind => kind.label(),
        };
        let _ = writeln!(
            page,
            "| `{}` | {values} | {} | {about} |",
            setting.key, setting.usual
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Theme, ThemeError};

    #[test]
    fn every_example_of_the_guide_is_a_good_theme() -> Result<(), ThemeError> {
        let examples: Vec<String> = course()
            .into_iter()
            .filter_map(|block| match block {
                Block::Code(code) => Some(code),
                _ => None,
            })
            .collect();
        assert!(examples.len() >= 10);
        for example in examples {
            Theme::parse(&example)?.review()?;
            assert_eq!(crate::code::inspect(&example).1, [], "{example}");
        }
        Ok(())
    }

    #[test]
    fn the_reference_is_inside_the_guide() {
        let page = page();
        assert!(!page.contains("<!--"));
        for key in ["refraction", "pattern-fill", "player-play", "readable"] {
            assert!(page.contains(key), "{key}");
        }
    }

    #[test]
    fn the_course_keeps_its_tables_and_lists() {
        let course = course();
        assert!(course.contains(&Block::Row(
            "\"cover\"".to_owned(),
            "la couleur de la pochette du titre en cours".to_owned()
        )));
        assert!(matches!(course.first(), Some(Block::Text(_))));
        assert!(
            course
                .iter()
                .any(|block| matches!(block, Block::Point(number, _) if number == "1"))
        );
    }
}
