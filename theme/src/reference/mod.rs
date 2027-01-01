mod chapters;
mod schema;

pub use chapters::{CHAPTERS, FIGURE, LIGHT};
pub use schema::schema;

#[derive(Clone, Copy, Debug)]
pub enum Kind {
    Line(usize),
    Font,
    Color,
    Ink,
    Inks,
    Number(u16, u16, &'static str),
    Choice(&'static [(&'static str, &'static str)]),
    Words(&'static [(&'static str, &'static str)]),
    Switch,
    List(&'static [Setting], usize),
}

#[derive(Clone, Copy, Debug)]
pub struct Setting {
    pub key: &'static str,
    pub kind: Kind,
    pub usual: &'static str,
    pub label: &'static str,
    pub about: &'static str,
    pub needed: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct Member {
    pub key: &'static str,
    pub name: &'static str,
    pub label: &'static str,
    pub settings: &'static [Setting],
}

#[derive(Clone, Copy, Debug)]
pub struct Chapter {
    pub key: &'static str,
    pub title: &'static str,
    pub about: &'static str,
    pub members: &'static [Member],
    pub settings: &'static [Setting],
}

impl Chapter {
    pub fn named(key: &str) -> Option<&'static Self> {
        CHAPTERS.iter().find(|chapter| chapter.key == key)
    }

    pub fn families(&self) -> Vec<Vec<&'static Member>> {
        let mut families: Vec<Vec<&'static Member>> = Vec::new();
        for member in self.members {
            let family = families.iter_mut().find(|family| {
                family
                    .first()
                    .is_some_and(|first| std::ptr::eq(first.settings, member.settings))
            });
            match family {
                Some(family) => family.push(member),
                None => families.push(vec![member]),
            }
        }
        families
    }

    pub fn member(&self, key: &str) -> Option<&'static Member> {
        self.members.iter().find(|member| member.key == key)
    }
}

pub fn identity() -> &'static [Setting] {
    Chapter::named("").map_or(&[], |chapter| chapter.settings)
}

impl Kind {
    pub fn label(self) -> String {
        match self {
            Self::Line(longest) => format!("texte, {longest} lettres au plus"),
            Self::Font => "nom d’une police".to_owned(),
            Self::Color => "couleur, sans transparence".to_owned(),
            Self::Ink => "couleur".to_owned(),
            Self::Inks => "couleur ou dégradé".to_owned(),
            Self::Number(least, most, "") => format!("{least} à {most}"),
            Self::Number(least, most, unit) => format!("{least} à {most} {unit}"),
            Self::Choice(choices) => names(choices, " ou "),
            Self::Words(choices) => format!("liste : {}", names(choices, ", ")),
            Self::Switch => "true ou false".to_owned(),
            Self::List(_, most) => format!("liste, {most} au plus"),
        }
    }
}

fn names(choices: &[(&str, &str)], between: &str) -> String {
    let names: Vec<&str> = choices.iter().map(|(name, _)| *name).collect();
    names.join(between)
}

#[cfg(test)]
mod tests;
