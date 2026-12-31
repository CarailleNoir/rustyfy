use serde_json::{Map, Value, json};

use crate::Tone;

const DIALECT: &str = "http://json-schema.org/draft-07/schema#";

#[derive(Clone, Copy, Debug)]
pub enum Kind {
    Line(usize),
    Color,
    Ink,
    Inks,
    Number(u16, u16),
    Choice(&'static [&'static str]),
    Switch,
    Lights,
}

#[derive(Clone, Copy, Debug)]
pub struct Setting {
    pub key: &'static str,
    pub kind: Kind,
    pub usual: &'static str,
    pub about: &'static str,
}

pub struct Chapter {
    pub key: &'static str,
    pub title: &'static str,
    pub about: &'static str,
    pub members: &'static [(&'static str, &'static str)],
    pub settings: &'static [Setting],
}

const fn setting(
    key: &'static str,
    kind: Kind,
    usual: &'static str,
    about: &'static str,
) -> Setting {
    Setting {
        key,
        kind,
        usual,
        about,
    }
}

pub const LIGHT: &[Setting] = &[
    setting("color", Kind::Ink, "obligatoire", "Couleur de la lumière"),
    setting(
        "x",
        Kind::Number(0, 100),
        "obligatoire",
        "Position : 0 = gauche, 100 = droite",
    ),
    setting(
        "y",
        Kind::Number(0, 100),
        "obligatoire",
        "Position : 0 = haut, 100 = bas",
    ),
    setting(
        "size",
        Kind::Number(5, 150),
        "obligatoire",
        "Rayon, en % de la largeur de la fenêtre",
    ),
];

pub const CHAPTERS: &[Chapter] = &[
    Chapter {
        key: "",
        title: "Identité",
        about: "Le seul réglage obligatoire est name. author l’est aussi pour publier.",
        members: &[],
        settings: &[
            setting("name", Kind::Line(32), "obligatoire", "Nom du thème"),
            setting("author", Kind::Line(32), "vide", "Ton pseudo"),
            setting(
                "description",
                Kind::Line(100),
                "vide",
                "Le thème en une phrase",
            ),
            setting(
                "font",
                Kind::Line(48),
                "celle de Spotify",
                "Police de tous les textes, elle doit être installée sur le PC",
            ),
        ],
    },
    Chapter {
        key: "colors",
        title: "Couleurs",
        about: "La palette. Ces noms servent aussi partout ailleurs : écrire accent 40% dans une zone suit la couleur principale.",
        members: &[],
        settings: &[
            setting(
                "window",
                Kind::Color,
                "#000000",
                "Tout au fond, derrière les panneaux",
            ),
            setting(
                "panel",
                Kind::Color,
                "#121212",
                "Bibliothèque, page, côté droit",
            ),
            setting(
                "surface",
                Kind::Color,
                "#1f1f1f",
                "Recherche, boutons ronds",
            ),
            setting("raised", Kind::Color, "#2a2a2a", "Surfaces au survol"),
            setting(
                "menu",
                Kind::Color,
                "#282828",
                "Clic droit et boîtes de dialogue",
            ),
            setting(
                "selected",
                Kind::Color,
                "#474747",
                "Playlist ouverte, sous la souris",
            ),
            setting("text", Kind::Color, "#ffffff", "Titres et boutons"),
            setting(
                "subdued",
                Kind::Color,
                "#b3b3b3",
                "Artistes, durées, détails",
            ),
            setting(
                "track",
                Kind::Color,
                "#4d4d4d",
                "Barres de volume et de progression vides",
            ),
            setting(
                "accent",
                Kind::Color,
                "#1ed760",
                "Bouton lecture, éléments actifs",
            ),
            setting(
                "on-accent",
                Kind::Color,
                "#000000",
                "Icône posée sur la couleur principale",
            ),
        ],
    },
    Chapter {
        key: "text",
        title: "Textes",
        about: "Le caractère des lettres.",
        members: &[],
        settings: &[
            setting(
                "title-font",
                Kind::Line(48),
                "comme font",
                "Police des grands titres",
            ),
            setting(
                "title-weight",
                Kind::Number(400, 900),
                "700",
                "Épaisseur des grands titres",
            ),
            setting(
                "weight",
                Kind::Number(300, 700),
                "400",
                "Épaisseur des textes simples",
            ),
        ],
    },
    Chapter {
        key: "shape",
        title: "Formes",
        about: "Les tailles, en pixels.",
        members: &[],
        settings: &[
            setting("panels", Kind::Number(0, 40), "8", "Arrondi des panneaux"),
            setting("covers", Kind::Number(0, 40), "4", "Arrondi des pochettes"),
            setting(
                "buttons",
                Kind::Number(0, 24),
                "16",
                "Arrondi des boutons : 0 = carré, 16 et plus = rond",
            ),
            setting("gap", Kind::Number(0, 32), "8", "Espace entre les panneaux"),
            setting("rows", Kind::Number(48, 72), "56", "Hauteur des lignes"),
            setting(
                "cards",
                Kind::Number(120, 200),
                "154",
                "Taille des pochettes",
            ),
        ],
    },
    Chapter {
        key: "layout",
        title: "Disposition",
        about: "Où vont les grands blocs.",
        members: &[],
        settings: &[
            setting(
                "library",
                Kind::Choice(&["left", "right"]),
                "left",
                "Côté de la bibliothèque",
            ),
            setting(
                "player",
                Kind::Choice(&["bottom", "top"]),
                "bottom",
                "Place de la barre de lecture",
            ),
            setting(
                "player-margin",
                Kind::Number(0, 40),
                "0",
                "Détache la barre de lecture du bord : elle flotte",
            ),
            setting(
                "player-width",
                Kind::Number(50, 100),
                "100",
                "Largeur de la barre de lecture, en % de la fenêtre",
            ),
            setting(
                "gradients",
                Kind::Switch,
                "true",
                "Le haut des pages prend la couleur de la pochette",
            ),
        ],
    },
    Chapter {
        key: "backdrop",
        title: "Décor",
        about: "Ce qu’on voit derrière tout, à travers les zones de verre.",
        members: &[],
        settings: &[
            setting(
                "source",
                Kind::Choice(&["colors", "cover"]),
                "colors",
                "colors = fill et lights, cover = la pochette du titre en cours, floutée, qui change à chaque titre",
            ),
            setting(
                "fill",
                Kind::Inks,
                "window",
                "Une couleur, ou un dégradé de 2 à 5 couleurs",
            ),
            setting(
                "angle",
                Kind::Number(0, 360),
                "180",
                "Direction du dégradé : 180 = de haut en bas, 90 = vers la droite",
            ),
            setting(
                "lights",
                Kind::Lights,
                "aucune",
                "Jusqu’à 8 taches de lumière douces posées sur le décor",
            ),
            setting("blur", Kind::Number(0, 100), "60", "Flou de la pochette"),
            setting(
                "saturation",
                Kind::Number(0, 250),
                "100",
                "Couleurs de la pochette : 0 = gris, 200 = très vives",
            ),
            setting(
                "dim",
                Kind::Number(0, 100),
                "0",
                "Voile de la couleur window par-dessus le décor",
            ),
            setting("grain", Kind::Number(0, 100), "0", "Grain de pellicule"),
        ],
    },
    Chapter {
        key: "zones",
        title: "Zones de verre",
        about: "Les grands blocs. Mets les réglages communs dans all, puis seulement les différences dans chaque zone. top et player restent transparents tant que tu ne leur donnes rien.",
        members: &[
            ("all", "Commun à toutes les zones"),
            ("top", "Barre du haut"),
            ("library", "Bibliothèque"),
            ("page", "Page au centre"),
            ("side", "Panneau de droite"),
            ("player", "Barre de lecture"),
            ("menu", "Clic droit et boîtes de dialogue"),
        ],
        settings: &[
            setting(
                "fill",
                Kind::Inks,
                "panel",
                "Teinte posée sur le verre. Avec un petit %, on voit à travers",
            ),
            setting(
                "angle",
                Kind::Number(0, 360),
                "180",
                "Direction du dégradé de fill",
            ),
            setting(
                "blur",
                Kind::Number(0, 80),
                "0",
                "Flou de ce qu’il y a derrière",
            ),
            setting(
                "saturation",
                Kind::Number(0, 250),
                "100",
                "Couleurs derrière le verre, 180 = effet Apple",
            ),
            setting(
                "refraction",
                Kind::Number(0, 100),
                "0",
                "Déforme le décor sur les bords, comme une loupe",
            ),
            setting(
                "shine",
                Kind::Number(0, 100),
                "0",
                "Reflet de lumière sur le contour",
            ),
            setting("border", Kind::Number(0, 4), "0", "Épaisseur du contour"),
            setting("border-fill", Kind::Ink, "text 15%", "Couleur du contour"),
            setting(
                "shadow",
                Kind::Number(0, 60),
                "0",
                "Taille de l’ombre autour",
            ),
            setting(
                "shadow-fill",
                Kind::Ink,
                "#000000 40%",
                "Couleur de l’ombre",
            ),
            setting("radius", Kind::Number(0, 44), "shape.panels", "Arrondi"),
        ],
    },
    Chapter {
        key: "parts",
        title: "Éléments",
        about: "Les petits éléments. all s’applique à tous, sauf play et rows qui se règlent à part.",
        members: &[
            ("all", "Commun à tous les éléments"),
            ("bubbles", "Accueil, recherche, Créer, compte"),
            ("chips", "Filtres : Tout, Musique, Podcasts"),
            ("buttons", "Boutons avec du texte"),
            ("play", "Bouton lecture des pages"),
            ("cards", "Albums et playlists en grille"),
            ("tiles", "Raccourcis en haut de l’accueil"),
            ("rows", "Lignes de titres et de la bibliothèque"),
            ("fields", "Champs à remplir"),
        ],
        settings: &[
            setting("fill", Kind::Inks, "selon l’élément", "Fond"),
            setting(
                "hover",
                Kind::Inks,
                "fill un peu plus fort",
                "Fond sous la souris",
            ),
            setting(
                "active",
                Kind::Inks,
                "selon l’élément",
                "Fond quand il est choisi",
            ),
            setting("angle", Kind::Number(0, 360), "180", "Direction du dégradé"),
            setting(
                "shine",
                Kind::Number(0, 100),
                "0",
                "Reflet en haut, avec un contour clair",
            ),
            setting("border", Kind::Number(0, 4), "0", "Épaisseur du contour"),
            setting("border-fill", Kind::Ink, "text 45%", "Couleur du contour"),
            setting(
                "shadow",
                Kind::Number(0, 40),
                "0",
                "Taille de l’ombre, pour des fonds pleins",
            ),
            setting(
                "shadow-fill",
                Kind::Ink,
                "#000000 30%",
                "Couleur de l’ombre",
            ),
            setting("radius", Kind::Number(0, 44), "selon shape", "Arrondi"),
        ],
    },
];

impl Kind {
    pub fn label(self) -> String {
        match self {
            Self::Line(longest) => format!("texte, {longest} lettres au plus"),
            Self::Color => "#rrvvbb".to_owned(),
            Self::Ink => "couleur".to_owned(),
            Self::Inks => "couleur ou dégradé".to_owned(),
            Self::Number(least, most) => format!("{least} à {most}"),
            Self::Choice(choices) => choices.join(" ou "),
            Self::Switch => "true ou false".to_owned(),
            Self::Lights => "liste".to_owned(),
        }
    }

    pub fn example(self) -> Value {
        match self {
            Self::Line(_) => json!("Exemple"),
            Self::Color => json!("#336699"),
            Self::Ink => json!("accent 40%"),
            Self::Inks => json!(["#ffffff 20%", "accent"]),
            Self::Number(least, most) => json!(least + (most - least) / 3),
            Self::Choice(choices) => json!(choices.last()),
            Self::Switch => json!(false),
            Self::Lights => json!([group(LIGHT, |setting| setting.kind.example())]),
        }
    }

    fn schema(self) -> Value {
        let names: Vec<&str> = Tone::NAMES.iter().map(|(name, _)| *name).collect();
        let ink = json!({
            "type": "string",
            "pattern": format!("^(#[0-9a-fA-F]{{6}}|{})( (100|[0-9]{{1,2}})%)?$", names.join("|")),
            "examples": names,
        });
        match self {
            Self::Line(longest) => json!({ "type": "string", "maxLength": longest }),
            Self::Color => {
                json!({ "type": "string", "pattern": "^#[0-9a-fA-F]{6}$", "format": "color" })
            }
            Self::Ink => ink,
            Self::Inks => json!({
                "anyOf": [ink, { "type": "array", "items": ink, "minItems": 1, "maxItems": 5 }]
            }),
            Self::Number(least, most) => {
                json!({ "type": "integer", "minimum": least, "maximum": most })
            }
            Self::Choice(choices) => json!({ "enum": choices }),
            Self::Switch => json!({ "type": "boolean" }),
            Self::Lights => json!({
                "type": "array",
                "maxItems": crate::MOST_LIGHTS,
                "items": object(LIGHT, true),
            }),
        }
    }
}

fn group(settings: &[Setting], value: impl Fn(&Setting) -> Value) -> Value {
    settings
        .iter()
        .map(|setting| (setting.key.to_owned(), value(setting)))
        .collect::<Map<_, _>>()
        .into()
}

fn object(settings: &[Setting], whole: bool) -> Value {
    let mut schema = json!({
        "type": "object",
        "additionalProperties": false,
        "properties": group(settings, described),
    });
    if whole {
        let keys: Vec<&str> = settings.iter().map(|setting| setting.key).collect();
        schema["required"] = json!(keys);
    }
    schema
}

fn described(setting: &Setting) -> Value {
    let mut schema = setting.kind.schema();
    let limits = match setting.kind {
        Kind::Number(least, most) => format!(" ({least} à {most})"),
        _ => String::new(),
    };
    schema["description"] = json!(format!(
        "{}{limits}. De base : {}",
        setting.about, setting.usual
    ));
    schema
}

pub fn schema() -> Value {
    let mut properties = Map::new();
    properties.insert("$schema".to_owned(), json!({ "type": "string" }));
    for chapter in CHAPTERS {
        let content = object(chapter.settings, false);
        if chapter.key.is_empty() {
            if let Some(own) = content["properties"].as_object() {
                properties.extend(own.clone());
            }
            continue;
        }
        let mut content = if chapter.members.is_empty() {
            content
        } else {
            let members: Map<String, Value> = chapter
                .members
                .iter()
                .map(|(key, about)| {
                    let mut member = content.clone();
                    member["description"] = json!(about);
                    ((*key).to_owned(), member)
                })
                .collect();
            json!({ "type": "object", "additionalProperties": false, "properties": members })
        };
        content["description"] = json!(chapter.about);
        properties.insert(chapter.key.to_owned(), content);
    }
    json!({
        "$schema": DIALECT,
        "title": "Thème Rustyfy",
        "type": "object",
        "additionalProperties": false,
        "required": ["name"],
        "properties": properties,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Theme, ThemeError};

    fn complete() -> Value {
        let mut theme = Map::new();
        for chapter in CHAPTERS {
            let content = group(chapter.settings, |setting| setting.kind.example());
            if chapter.key.is_empty() {
                if let Value::Object(own) = content {
                    theme.extend(own);
                }
            } else if chapter.members.is_empty() {
                theme.insert(chapter.key.to_owned(), content);
            } else {
                let members: Map<String, Value> = chapter
                    .members
                    .iter()
                    .map(|(key, _)| ((*key).to_owned(), content.clone()))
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
    fn nothing_is_missing_from_the_reference() {
        let documented = |settings: &[Setting]| {
            let mut keys: Vec<String> = settings.iter().map(|s| s.key.to_owned()).collect();
            keys.sort();
            keys
        };
        for chapter in CHAPTERS.iter().filter(|chapter| !chapter.key.is_empty()) {
            let inside = json!({ "?": 1 });
            let (content, mut expected) = match chapter.members.first() {
                Some((member, _)) => (json!({ *member: inside }), documented(chapter.settings)),
                None => (inside, documented(chapter.settings)),
            };
            let text = json!({ "name": "a", chapter.key: content }).to_string();
            let refusal = serde_json::from_str::<Theme>(&text)
                .err()
                .map(|error| error.to_string())
                .unwrap_or_default();
            let mut understood: Vec<String> = refusal
                .split('`')
                .skip(3)
                .step_by(2)
                .map(str::to_owned)
                .collect();
            understood.sort();
            expected.sort();
            assert_eq!(understood, expected, "{}", chapter.key);
        }
    }
}
