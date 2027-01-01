use super::place::{Shelf, chapters, setting_at, shelf, spot};
use super::{Content, tree};
use crate::reference::{Kind, Setting};

#[derive(Clone, Debug)]
pub struct Help {
    pub path: Vec<String>,
    pub title: String,
    pub about: String,
    pub setting: Option<&'static Setting>,
}

pub fn help(text: &str, caret: usize) -> Option<Help> {
    let root = tree(text);
    let path = path_at(&root, caret).or_else(|| spot(text, caret).map(|spot| spot.path))?;
    let Some(setting) = setting_at(&path) else {
        return about_group(&path);
    };
    let words: Vec<&str> = path.iter().map(String::as_str).collect();
    let chosen = root
        .at(&words)
        .and_then(|node| match (&node.content, setting.kind) {
            (Content::Text(text), Kind::Choice(choices) | Kind::Words(choices)) => choices
                .iter()
                .find(|(name, _)| name == text)
                .map(|(name, about)| format!("\n{name} : {about}")),
            _ => None,
        });
    Some(Help {
        title: setting.label.to_owned(),
        about: format!("{}{}", setting.about, chosen.unwrap_or_default()),
        setting: Some(setting),
        path,
    })
}

fn about_group(path: &[String]) -> Option<Help> {
    let (title, about) = match path {
        [] => (
            "Le thème".to_owned(),
            "Écris un réglage, ou appuie sur Ctrl+Espace pour tout voir".to_owned(),
        ),
        [first] if first == "vars" => (
            "Variables".to_owned(),
            "Tes propres valeurs, à réutiliser partout avec $nom".to_owned(),
        ),
        [first, name] if first == "vars" => (
            format!("${name}"),
            "Ta variable. Change-la ici, tout suit".to_owned(),
        ),
        [key] => {
            let chapter = chapters().find(|chapter| chapter.key == key)?;
            (chapter.title.to_owned(), chapter.about.to_owned())
        }
        [parent, key] => {
            let Some(Shelf::Members(members)) = shelf(std::slice::from_ref(parent)) else {
                return None;
            };
            let member = members.iter().find(|member| member.key == key)?;
            (member.label.to_owned(), format!("{parent}.{key}"))
        }
        _ => return None,
    };
    Some(Help {
        path: path.to_vec(),
        title,
        about,
        setting: None,
    })
}

fn path_at(node: &super::Node, caret: usize) -> Option<Vec<String>> {
    if !node.span.holds(caret) {
        return None;
    }
    let inside = match &node.content {
        Content::Group(entries) => entries.iter().find_map(|entry| {
            if entry.key_span.holds(caret) {
                return Some(vec![entry.key.clone()]);
            }
            let mut path = path_at(&entry.value, caret)?;
            path.insert(0, entry.key.clone());
            Some(path)
        }),
        Content::List(items) => items.iter().enumerate().find_map(|(index, item)| {
            let mut path = path_at(item, caret)?;
            path.insert(0, index.to_string());
            Some(path)
        }),
        _ => None,
    };
    inside.or_else(|| {
        let solid = !matches!(node.content, Content::Group(_) | Content::List(_));
        (solid || caret == node.span.start).then(Vec::new)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn title(text: &str) -> String {
        let caret = text.find('|').unwrap_or_default();
        help(&text.replace('|', ""), caret)
            .map(|help| help.title)
            .unwrap_or_default()
    }

    #[test]
    fn help_follows_the_caret() {
        assert_eq!(
            title(r#"{"shape":{"ga|p":3}}"#),
            "Espace entre les panneaux"
        );
        assert_eq!(
            title(r#"{"shape":{"gap":3|}}"#),
            "Espace entre les panneaux"
        );
        assert_eq!(title(r#"{"sha|pe":{"gap":3}}"#), "Formes");
        assert_eq!(
            title(r#"{"zones":{"men|u":{}}}"#),
            "Clic droit et boîtes de dialogue"
        );
        assert_eq!(
            title(r#"{"zones":{"menu":{"fill":["text","pan|el"]}}}"#),
            "Teinte"
        );
        assert_eq!(
            title(r#"{"backdrop":{"lights":[{"x":|3}]}}"#),
            "Position horizontale"
        );
    }
}
