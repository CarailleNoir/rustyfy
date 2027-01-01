use std::collections::BTreeMap;

use super::{Desk, Draft, HintKind};
use crate::code::check::named;
use crate::code::format::quoted;
use crate::code::tree::{Content, Node};
use crate::code::words::resemblance;
use crate::{Color, Ink, Palette, RECIPES, Theme, Tone};

const STRENGTHS: [u8; 8] = [5, 10, 20, 30, 45, 60, 75, 90];
const MOST_OWN: usize = 12;
const OWN: usize = 1;
const LAST: usize = 2;
const CARDINAL: [(&str, &str); 3] = [
    (
        "[\"accent\", \"spin(accent, 60)\"]",
        "accent vers une couleur voisine",
    ),
    ("[\"panel\", \"window\"]", "du panneau vers le fond"),
    ("[\"accent 40%\", \"accent 0%\"]", "accent qui disparaît"),
];

impl Desk<'_> {
    fn palette(&self) -> Palette {
        let theme = Theme::parse(self.text).ok().unwrap_or_else(|| {
            let mut theme = Theme::default();
            if let Some(colors) = self.root.entry("colors") {
                theme.colors = known_colors(&colors.value);
            }
            theme
        });
        theme.still()
    }

    pub(super) fn colors(&mut self, whole: bool) {
        let palette = self.palette();
        if !whole && self.strengths(&palette) {
            return;
        }
        let own = (self
            .spot
            .path
            .first()
            .is_some_and(|first| first == "colors"))
        .then(|| self.spot.path.last().cloned())
        .flatten();
        for (name, tone) in Tone::NAMES {
            if own.as_deref() == Some(name) {
                continue;
            }
            if let Some(rank) = resemblance(&self.sought, name) {
                let about = if tone == Tone::Cover {
                    "La couleur de la pochette du titre en cours"
                } else {
                    "Suit la palette du thème"
                };
                self.shade(rank, name, palette.color(tone), HintKind::Color, about);
            }
        }
        self.variables(|content| matches!(content, Content::Text(_)));
        self.recipes(&palette);
        let mut written: BTreeMap<String, usize> = BTreeMap::new();
        count(&self.root, &mut written);
        let mut written: Vec<(String, usize)> = written.into_iter().collect();
        written.sort_by_key(|(_, count)| usize::MAX - count);
        for (code, _) in written.into_iter().take(MOST_OWN) {
            if let (true, Some(color)) = (
                code.starts_with(&self.sought) && code != self.sought,
                Color::parse(&code),
            ) {
                self.shade(OWN, &code, color, HintKind::Color, "Déjà dans ce thème");
            }
        }
        if self.sought.len() > 1 {
            for (name, color) in named(&self.sought) {
                let code = color.to_string();
                self.drafts.push(Draft {
                    detail: code.clone(),
                    shade: Some(color),
                    ..Draft::new(HintKind::Color, name, quoted(&code))
                });
            }
        }
    }

    fn strengths(&mut self, palette: &Palette) -> bool {
        let typed = self.spot.typed.trim_start();
        let Some((shade, dose)) = typed.rsplit_once(' ') else {
            return false;
        };
        let Some(ink) = Ink::parse(&self.spoken(shade)) else {
            return false;
        };
        let digits = dose.trim_end_matches('%');
        let typed: Option<u8> = digits.parse().ok().filter(|typed| *typed <= 100);
        let mut steps: Vec<u8> = typed.into_iter().collect();
        let wanted = STRENGTHS
            .into_iter()
            .filter(|step| step.to_string().starts_with(digits) && typed != Some(*step));
        steps.extend(wanted);
        let behind = palette.colors.panel;
        let shade = shade.trim_end().to_owned();
        for step in steps {
            let label = format!("{shade} {step}%");
            let color = palette.paint(ink).over(behind, f32::from(step) / 100.0);
            self.shade(0, &label, color, HintKind::Color, "Transparence");
        }
        true
    }

    fn spoken(&self, text: &str) -> String {
        let mut text = text.to_owned();
        for entry in self
            .root
            .entry("vars")
            .map_or(&[][..], |vars| vars.value.entries())
        {
            if let Content::Text(own) = &entry.value.content {
                text = text.replace(&format!("${}", entry.key), own);
            }
        }
        text
    }

    fn recipes(&mut self, palette: &Palette) {
        for recipe in RECIPES {
            let Some(rank) = self.rank(recipe.name, recipe.about) else {
                continue;
            };
            let color = Ink::parse(recipe.shape).map(|ink| palette.paint(ink));
            self.drafts.push(Draft {
                rank: rank + LAST,
                detail: recipe.about.to_owned(),
                shade: color,
                ..Draft::new(HintKind::Function, recipe.shape, quoted(recipe.shape))
            });
        }
    }

    pub(super) fn variables(&mut self, fits: impl Fn(&Content) -> bool) {
        let palette = self.palette();
        let found: Vec<(usize, String, Option<Color>)> = self
            .root
            .entry("vars")
            .map_or(&[][..], |vars| vars.value.entries())
            .iter()
            .filter(|entry| fits(&entry.value.content))
            .filter_map(|entry| {
                let name = format!("${}", entry.key);
                let rank = resemblance(&self.sought, &name)
                    .or_else(|| resemblance(&self.sought, &entry.key))?;
                let Content::Text(text) = &entry.value.content else {
                    return Some((rank, name, None));
                };
                let ink = Ink::parse(&self.spoken(text));
                Some((rank, name, ink.map(|ink| palette.paint(ink))))
            })
            .collect();
        for (rank, name, shade) in found {
            self.drafts.push(Draft {
                rank,
                detail: "ta variable".to_owned(),
                shade,
                ..Draft::new(HintKind::Variable, &name, quoted(&name))
            });
        }
    }

    pub(super) fn gradients(&mut self) {
        if !self.sought.is_empty() && !"degrade".starts_with(&self.sought) {
            return;
        }
        for (text, about) in CARDINAL {
            self.drafts.push(Draft {
                rank: LAST + LAST,
                detail: about.to_owned(),
                ..Draft::new(HintKind::Snippet, "dégradé", text.to_owned())
            });
        }
    }

    fn shade(&mut self, rank: usize, name: &str, color: Color, kind: HintKind, about: &str) {
        self.drafts.push(Draft {
            rank,
            detail: about.to_owned(),
            shade: Some(color),
            ..Draft::new(kind, name, quoted(name))
        });
    }
}

fn known_colors(node: &Node) -> crate::Colors<Ink> {
    let mut value = serde_json::Map::new();
    for entry in node.entries() {
        if let (Content::Text(text), Some(_)) = (&entry.value.content, Tone::parse(&entry.key))
            && Ink::parse(text).is_some()
        {
            value.insert(entry.key.clone(), text.clone().into());
        }
    }
    serde_json::from_value(value.into()).unwrap_or_default()
}

fn count(node: &Node, found: &mut BTreeMap<String, usize>) {
    match &node.content {
        Content::Group(entries) => {
            for entry in entries {
                count(&entry.value, found);
            }
        }
        Content::List(items) => {
            for item in items {
                count(item, found);
            }
        }
        Content::Text(text) => {
            for (start, _) in text.match_indices('#') {
                let code = text.get(start..start + 7).unwrap_or_default();
                if Color::parse(code).is_some() {
                    *found.entry(code.to_lowercase()).or_default() += 1;
                }
            }
        }
        _ => {}
    }
}
