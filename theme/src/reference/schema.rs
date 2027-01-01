use serde_json::{Map, Value, json};

use super::{CHAPTERS, Kind, Setting};
use crate::{MOST_INKS, RECIPES, Tone};

const DIALECT: &str = "http://json-schema.org/draft-07/schema#";

fn ink(whole: bool) -> Value {
    let names = Tone::NAMES.iter().map(|(name, _)| *name);
    let recipes = RECIPES.iter().map(|recipe| recipe.shape);
    let strength = if whole { "" } else { "( +[0-9]{1,3}%)?" };
    json!({
        "type": "string",
        "pattern": format!("^(#[0-9a-fA-F]{{6}}|[a-z-]+|\\$[a-z0-9-]+|[a-z]+\\(.+\\)){strength}$"),
        "examples": names.chain(recipes).collect::<Vec<_>>(),
    })
}

fn shared(name: &str) -> Value {
    json!({ "allOf": [{ "$ref": format!("#/definitions/{name}") }] })
}

fn either(own: Value) -> Value {
    json!({ "anyOf": [own, { "type": "string", "pattern": "^\\$[a-z0-9-]+$" }] })
}

fn choices(choices: &[(&str, &str)]) -> Value {
    let names: Vec<&str> = choices.iter().map(|(name, _)| *name).collect();
    json!({ "enum": names })
}

impl Kind {
    fn schema(self) -> Value {
        match self {
            Self::Line(longest) => json!({ "type": "string", "maxLength": longest }),
            Self::Font => json!({ "type": "string", "maxLength": 48 }),
            Self::Color => shared("color"),
            Self::Ink => shared("ink"),
            Self::Inks => shared("inks"),
            Self::Number(least, most, _) => {
                either(json!({ "type": "integer", "minimum": least, "maximum": most }))
            }
            Self::Choice(names) => either(choices(names)),
            Self::Words(names) => json!({ "type": "array", "items": choices(names) }),
            Self::Switch => either(json!({ "type": "boolean" })),
            Self::List(settings, most) => json!({
                "type": "array",
                "maxItems": most,
                "items": object(settings),
            }),
        }
    }
}

fn object(settings: &[Setting]) -> Value {
    let properties: Map<String, Value> = settings
        .iter()
        .map(|setting| (setting.key.to_owned(), described(setting)))
        .collect();
    let needed: Vec<&str> = settings
        .iter()
        .filter(|setting| setting.needed)
        .map(|setting| setting.key)
        .collect();
    let mut schema = json!({
        "type": "object",
        "additionalProperties": false,
        "properties": properties,
    });
    if !needed.is_empty() {
        schema["required"] = json!(needed);
    }
    schema
}

fn described(setting: &Setting) -> Value {
    let mut schema = setting.kind.schema();
    schema["description"] = json!(format!(
        "{}. {} ({}). De base : {}",
        setting.label,
        setting.about,
        setting.kind.label(),
        setting.usual
    ));
    schema
}

pub fn schema() -> Value {
    let mut whole = json!({ "properties": {} });
    let mut definitions = json!({
        "color": ink(true),
        "ink": ink(false),
        "inks": {
            "anyOf": [
                shared("ink"),
                { "type": "array", "items": shared("ink"), "minItems": 1, "maxItems": MOST_INKS },
            ]
        },
    });
    for chapter in CHAPTERS {
        if chapter.key.is_empty() {
            whole = object(chapter.settings);
            continue;
        }
        let mut content = if chapter.members.is_empty() {
            object(chapter.settings)
        } else {
            let mut members = Map::new();
            for family in chapter.families() {
                let Some(first) = family.first() else {
                    continue;
                };
                let name = format!("{}-{}", chapter.key, first.key);
                definitions[name.as_str()] = object(first.settings);
                for member in family {
                    let mut content = shared(&name);
                    content["description"] = json!(member.label);
                    members.insert(member.key.to_owned(), content);
                }
            }
            json!({ "type": "object", "additionalProperties": false, "properties": members })
        };
        content["description"] = json!(chapter.about);
        whole["properties"][chapter.key] = content;
    }
    whole["properties"]["$schema"] = json!({ "type": "string" });
    whole["properties"]["vars"] = json!({
        "type": "object",
        "description": "Tes propres valeurs, à réutiliser partout avec $nom",
    });
    whole["definitions"] = definitions;
    whole["$schema"] = json!(DIALECT);
    whole["title"] = json!("Thème Rustyfy");
    whole["allowTrailingCommas"] = json!(true);
    whole
}
