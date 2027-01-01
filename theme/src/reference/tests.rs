use serde_json::{Map, Value, json};

use super::*;
use crate::{Theme, ThemeError};

fn example(kind: Kind) -> Value {
    match kind {
        Kind::Line(_) | Kind::Font => json!("Exemple"),
        Kind::Color => json!("lighter(#336699, 10)"),
        Kind::Ink => json!("accent 40%"),
        Kind::Inks => json!(["#ffffff 20%", "accent"]),
        Kind::Number(least, most, _) => json!(least + (most - least) / 3),
        Kind::Choice(choices) => json!(choices.last().map(|(name, _)| *name)),
        Kind::Words(choices) => {
            json!(choices.iter().map(|(name, _)| *name).collect::<Vec<_>>())
        }
        Kind::Switch => json!(false),
        Kind::List(settings, _) => json!([group(settings)]),
    }
}

fn group(settings: &[Setting]) -> Value {
    settings
        .iter()
        .map(|setting| {
            let value = if setting.usual == "false" {
                json!(true)
            } else {
                example(setting.kind)
            };
            (setting.key.to_owned(), value)
        })
        .collect::<Map<_, _>>()
        .into()
}

fn complete() -> Value {
    let mut theme = Map::new();
    for chapter in CHAPTERS {
        if chapter.key.is_empty() {
            if let Value::Object(own) = group(chapter.settings) {
                theme.extend(own);
            }
        } else if chapter.members.is_empty() {
            theme.insert(chapter.key.to_owned(), group(chapter.settings));
        } else {
            let members: Map<String, Value> = chapter
                .members
                .iter()
                .map(|member| (member.key.to_owned(), group(member.settings)))
                .collect();
            theme.insert(chapter.key.to_owned(), members.into());
        }
    }
    theme.into()
}

#[test]
fn everything_in_the_reference_is_understood() -> Result<(), ThemeError> {
    let written = complete();
    let theme = Theme::parse(&written.to_string())?;
    let read: Value = serde_json::from_str(&theme.to_json()).unwrap_or_default();
    assert_eq!(read, written);
    Ok(())
}

#[test]
fn every_choice_is_understood() {
    for chapter in CHAPTERS.iter().filter(|chapter| !chapter.key.is_empty()) {
        for setting in chapter.settings {
            let Kind::Choice(choices) = setting.kind else {
                continue;
            };
            for (name, _) in choices {
                let text = json!({ "name": "a", chapter.key: { setting.key: name } }).to_string();
                assert!(Theme::parse(&text).is_ok(), "{text}");
            }
        }
    }
    let Some(Kind::Choice(shapes)) = FIGURE.first().map(|setting| setting.kind) else {
        return;
    };
    for (shape, _) in shapes {
        let figure = json!({ "shape": shape, "color": "text", "x": 1, "y": 1, "size": 1 });
        let text = json!({ "name": "a", "backdrop": { "shapes": [figure] } }).to_string();
        assert!(Theme::parse(&text).is_ok(), "{text}");
    }
}

#[test]
fn nothing_is_missing_from_the_reference() {
    let understood = |content: Value| {
        let refusal = serde_json::from_str::<Theme>(&content.to_string())
            .err()
            .map(|error| error.to_string())
            .unwrap_or_default();
        let mut keys: Vec<String> = refusal
            .split('`')
            .skip(3)
            .step_by(2)
            .map(str::to_owned)
            .collect();
        keys.sort();
        keys
    };
    let documented = |keys: Vec<&str>| {
        let mut keys: Vec<String> = keys.into_iter().map(str::to_owned).collect();
        keys.sort();
        keys
    };
    let keys = |settings: &[Setting]| documented(settings.iter().map(|one| one.key).collect());
    let strange = || json!({ "?": 1 });
    for chapter in CHAPTERS.iter().filter(|chapter| !chapter.key.is_empty()) {
        let inside = understood(json!({ "name": "a", chapter.key: strange() }));
        if chapter.members.is_empty() {
            assert_eq!(inside, keys(chapter.settings), "{}", chapter.key);
            continue;
        }
        let members = chapter.members.iter().map(|member| member.key).collect();
        assert_eq!(inside, documented(members), "{}", chapter.key);
        for member in chapter.members {
            let content = json!({ "name": "a", chapter.key: { member.key: strange() } });
            assert_eq!(understood(content), keys(member.settings), "{}", member.key);
        }
    }
}

#[test]
fn the_written_usual_values_are_the_real_ones() -> Result<(), ThemeError> {
    for chapter in CHAPTERS.iter().filter(|chapter| !chapter.key.is_empty()) {
        for setting in chapter.settings {
            let value = match setting.kind {
                Kind::Number(..) => setting
                    .usual
                    .parse::<u16>()
                    .map(|number| json!(number))
                    .ok(),
                Kind::Switch => Some(json!(setting.usual == "true")),
                Kind::Choice(_) | Kind::Color => Some(json!(setting.usual)),
                _ => None,
            };
            let Some(value) = value else {
                continue;
            };
            let text = json!({ "name": "Spotify", chapter.key: { setting.key: value } });
            let written = Theme::parse(&text.to_string())?;
            let read: Value = serde_json::from_str(&written.to_json()).unwrap_or_default();
            let usual: Value =
                serde_json::from_str(&Theme::default().to_json()).unwrap_or_default();
            if usual[chapter.key].get(setting.key).is_some() {
                assert_eq!(read[chapter.key], usual[chapter.key], "{}", setting.key);
            }
        }
    }
    Ok(())
}
