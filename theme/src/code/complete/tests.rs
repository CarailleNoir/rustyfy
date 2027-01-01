use super::*;
use crate::Theme;

fn hints(text: &str) -> Completion {
    let caret = text.find('|').unwrap_or(text.len());
    let fonts = ["Georgia".to_owned(), "Comic Sans MS".to_owned()];
    complete(&text.replace('|', ""), caret, &fonts)
}

fn labels(text: &str) -> Vec<String> {
    hints(text)
        .hints
        .into_iter()
        .map(|hint| hint.label)
        .collect()
}

fn accepted(text: &str, label: &str) -> String {
    let plain = text.replace('|', "");
    hints(text)
        .hints
        .iter()
        .find(|hint| hint.label == label)
        .map_or_else(
            || format!("no {label}"),
            |hint| {
                let mut done = hint.edit.apply(&plain);
                done.insert(hint.caret, '|');
                done
            },
        )
}

#[test]
fn settings_are_found_by_their_name_or_their_meaning() {
    assert_eq!(labels(r#"{"zones":{"all":{"blu|"}}}"#)[0], "blur");
    assert_eq!(labels(r#"{"zones":{"all":{"flou|"}}}"#)[0], "blur");
    assert!(labels(r#"{"shape":{"|"}}"#).contains(&"gap".to_owned()));
    assert!(!labels(r#"{"shape":{"gap":3,"|"}}"#).contains(&"gap".to_owned()));
    assert!(labels("{|}").contains(&"colors".to_owned()));
}

#[test]
fn a_chosen_setting_is_written_with_its_value_and_commas() {
    assert_eq!(
        accepted(r#"{"shape":{"ga|"}}"#, "gap"),
        r#"{"shape":{"gap": 8|}}"#
    );
    assert_eq!(
        accepted("{\n  \"font\": \"a\"\n  |\n}", "author"),
        "{\n  \"font\": \"a\",\n  \"author\": \"|\"\n}"
    );
    assert_eq!(
        accepted("{\n  |\n  \"font\": \"a\"\n}", "colors"),
        "{\n  \"colors\": {\n    |\n  },\n  \"font\": \"a\"\n}"
    );
    assert_eq!(
        accepted(r#"{"shape":{"ga|": 4}}"#, "gap"),
        r#"{"shape":{"gap"|: 4}}"#
    );
}

#[test]
fn values_fit_their_setting() {
    assert_eq!(labels(r#"{"layout":{"player":"|"}}"#), ["bottom", "top"]);
    assert_eq!(labels(r#"{"layout":{"gradients":|}}"#), ["true", "false"]);
    assert_eq!(labels(r#"{"shape":{"gap":|}}"#)[0], "8");
    assert_eq!(labels(r#"{"font":"comic|"}"#), ["Comic Sans MS"]);
    assert!(labels(r#"{"layout":{"hide":["|"]}}"#).contains(&"album".to_owned()));
    assert_eq!(labels(r#"{"backdrop":{"lights":[|]}}"#), ["Une lumière"]);
}

#[test]
fn colors_offer_names_functions_variables_and_strengths() {
    let text = r##"{"vars":{"glow":"#ff00aa"},"zones":{"all":{"fill":"|"}}}"##;
    let found = labels(text);
    for wanted in [
        "accent",
        "$glow",
        "#ff00aa",
        "lighter(accent, 20)",
        "dégradé",
    ] {
        assert!(found.contains(&wanted.to_owned()), "{wanted}");
    }
    let found = labels(r#"{"zones":{"all":{"fill":"accent 4|"}}}"#);
    assert_eq!(found, ["accent 4%", "accent 45%"]);
    assert_eq!(labels(r#"{"colors":{"text":"roug|"}}"#)[0], "rouge");
    assert!(!labels(r#"{"colors":{"accent":"|"}}"#).contains(&"accent".to_owned()));
}

#[test]
fn every_suggestion_leads_to_a_valid_theme() {
    for text in [
        r#"{"name":"a","zones":{"all":{"fill":"|"}}}"#,
        r#"{"name":"a","colors":{"menu":"|"}}"#,
        r#"{"name":"a","bars":{"fill":"|"}}"#,
        r#"{"name":"a","layout":{"player-order":"|"}}"#,
        r#"{"name":"a","backdrop":{"shapes":[|]}}"#,
        r#"{"name":"a","shape":{"gap":|}}"#,
    ] {
        let plain = text.replace('|', "");
        for hint in hints(text).hints {
            let done = hint.edit.apply(&plain);
            assert!(Theme::parse(&done).is_ok(), "{done}");
        }
    }
}

#[test]
fn every_snippet_is_a_good_theme() {
    for snippet in super::super::SNIPPETS {
        let text = with_snippet("{\n  \"name\": \"a\"\n}\n", snippet);
        let problems = crate::code::inspect(&text).1;
        assert_eq!(problems, [], "{}\n{text}", snippet.label);
        assert_eq!(crate::code::format(&text), text, "{}", snippet.label);
    }
}
