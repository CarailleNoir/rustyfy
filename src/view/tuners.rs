use rustyfy_theme::code::{self, Content, Node};
use rustyfy_theme::reference::{Kind, Setting};
use rustyfy_theme::{Ink, MOST_INKS, Palette};
use serde_json::Value;
use slint::{Model, VecModel};

use super::View;
use super::brushes::shade;
use super::desk::model;
use crate::ui::{Option as Choice, Stop, Tuner, TunerKind};

const DEGREES: &str = "degrés";
const NEW_STOP: &str = "accent 60%";

pub struct Ledger {
    root: Node,
    value: Value,
    palette: Palette,
}

pub fn settings(ledger: &Ledger, path: &[String], settings: &'static [Setting]) -> Vec<Tuner> {
    let mut tuners = Vec::new();
    for setting in settings {
        tuners.push(ledger.tuner(path, setting));
        if let Kind::List(inner, _) = setting.kind {
            for index in 0..ledger.length(path, setting) {
                let mut item = path.to_vec();
                item.extend([setting.key.to_owned(), index.to_string()]);
                let list = item.split_last().map_or(&[][..], |(_, list)| list);
                tuners.push(Tuner {
                    path: item.join(".").into(),
                    value: list.join(".").into(),
                    number: i32::try_from(index).unwrap_or_default(),
                    label: format!("{} {}", singular(setting.label), index + 1).into(),
                    kind: TunerKind::Heading,
                    ..Tuner::default()
                });
                tuners.extend(inner.iter().map(|setting| ledger.tuner(&item, setting)));
            }
        }
    }
    tuners
}

fn measured(number: i32, unit: &str) -> String {
    if unit == DEGREES {
        format!("{number}°")
    } else {
        format!("{number} {unit}").trim_end().to_owned()
    }
}

fn singular(label: &str) -> &str {
    label.strip_suffix('s').unwrap_or(label)
}

impl Ledger {
    pub fn new(text: &str, palette: Palette) -> Self {
        let reading = code::read(text);
        Self {
            root: reading.root,
            value: reading.value,
            palette,
        }
    }

    fn length(&self, path: &[String], setting: &Setting) -> usize {
        self.read(path, setting)
            .and_then(Value::as_array)
            .map_or(0, Vec::len)
    }

    fn read(&self, path: &[String], setting: &Setting) -> Option<&Value> {
        let keys = path.iter().map(String::as_str).chain([setting.key]);
        keys.into_iter().try_fold(&self.value, |value, key| {
            key.parse::<usize>()
                .ok()
                .and_then(|index| value.get(index))
                .or_else(|| value.get(key))
        })
    }

    fn written(&self, path: &[String], setting: &Setting) -> Vec<String> {
        let keys: Vec<&str> = path
            .iter()
            .map(String::as_str)
            .chain([setting.key])
            .collect();
        let text = |node: &Node| match &node.content {
            Content::Text(text) => text.clone(),
            _ => String::new(),
        };
        match self.root.at(&keys) {
            Some(Node {
                content: Content::List(items),
                ..
            }) => items.iter().map(text).collect(),
            Some(node) => vec![text(node)],
            None => Vec::new(),
        }
    }

    pub fn tuner(&self, path: &[String], setting: &'static Setting) -> Tuner {
        let value = self.read(path, setting);
        let words = value.and_then(Value::as_str);
        let mut keys = path.to_vec();
        keys.push(setting.key.to_owned());
        let shown = words.unwrap_or(setting.usual);
        let mut tuner = Tuner {
            path: keys.join(".").into(),
            label: setting.label.into(),
            about: setting.about.into(),
            own: value.is_some() && !setting.needed,
            value: words.unwrap_or_default().into(),
            usual: setting.usual.into(),
            ..Tuner::default()
        };
        match setting.kind {
            Kind::Line(_) => tuner.kind = TunerKind::Line,
            Kind::Font => tuner.kind = TunerKind::Font,
            Kind::List(_, most) => {
                tuner.kind = TunerKind::List;
                tuner.own = false;
                tuner.on = self.length(path, setting) < most;
            }
            Kind::Switch => {
                tuner.kind = TunerKind::Toggle;
                tuner.on = value
                    .and_then(Value::as_bool)
                    .unwrap_or(setting.usual == "true");
            }
            Kind::Number(least, most, unit) => {
                let usual = setting.usual.parse().ok();
                let number = value
                    .and_then(Value::as_u64)
                    .and_then(|number| i32::try_from(number).ok())
                    .or(usual);
                tuner.kind = TunerKind::Number;
                tuner.number = number.unwrap_or_else(|| i32::from(u16::midpoint(least, most)));
                tuner.value = number
                    .map_or_else(|| "auto".to_owned(), |number| measured(number, unit))
                    .into();
                (tuner.least, tuner.most) = (least.into(), most.into());
                tuner.unit = unit.into();
            }
            Kind::Choice(choices) => {
                tuner.kind = TunerKind::Choice;
                tuner.options = model(choices.iter().map(|(name, about)| Choice {
                    name: (*name).into(),
                    label: (*about).into(),
                    chosen: *name == shown,
                }));
            }
            Kind::Words(choices) => {
                let chosen = self.written(path, setting);
                tuner.kind = TunerKind::Words;
                tuner.options = model(choices.iter().map(|(name, about)| Choice {
                    name: (*name).into(),
                    label: (*about).into(),
                    chosen: chosen.iter().any(|word| word == name),
                }));
            }
            Kind::Color | Kind::Ink | Kind::Inks => self.paint(&mut tuner, path, setting),
        }
        tuner
    }

    fn paint(&self, tuner: &mut Tuner, path: &[String], setting: &'static Setting) {
        let written = self.written(path, setting);
        let resolved: Vec<&str> = match self.read(path, setting) {
            Some(Value::Array(inks)) => inks.iter().filter_map(Value::as_str).collect(),
            Some(Value::String(ink)) => vec![ink],
            _ => vec![setting.usual],
        };
        let stops = resolved.iter().enumerate().filter_map(|(index, text)| {
            let ink = Ink::parse(text)?;
            Some(Stop {
                code: written.get(index).map_or(*text, String::as_str).into(),
                shade: shade(ink, &self.palette),
                strength: ink.strength.into(),
            })
        });
        let stops: Vec<Stop> = stops.collect();
        tuner.kind = TunerKind::Paint;
        tuner.sheer = !matches!(setting.kind, Kind::Color);
        tuner.graded = matches!(setting.kind, Kind::Inks) && stops.len() < MOST_INKS;
        tuner.stops = model(stops);
    }
}

pub fn pour(model: &VecModel<Tuner>, tuners: Vec<Tuner>) {
    let same = model.row_count() == tuners.len()
        && model
            .iter()
            .zip(&tuners)
            .all(|(known, tuner)| known.path == tuner.path);
    if !same {
        model.set_vec(tuners);
        return;
    }
    for (row, tuner) in tuners.into_iter().enumerate() {
        if model
            .row_data(row)
            .is_none_or(|known| differs(&known, &tuner))
        {
            model.set_row_data(row, tuner);
        }
    }
}

fn differs(one: &Tuner, two: &Tuner) -> bool {
    let options = one.options.iter().eq(two.options.iter());
    let stops = one.stops.iter().eq(two.stops.iter());
    let plain = |tuner: &Tuner| Tuner {
        options: slint::ModelRc::default(),
        stops: slint::ModelRc::default(),
        ..tuner.clone()
    };
    !options || !stops || plain(one) != plain(two)
}

impl View {
    pub(super) fn tune(&mut self, path: &str, stop: i32, value: &str) {
        let keys: Vec<String> = path.split('.').map(str::to_owned).collect();
        let Some(setting) = code::setting_at(&keys) else {
            return;
        };
        let Some(draft) = &self.workshop.draft else {
            return;
        };
        let ledger = Ledger::new(&draft.hand.text, draft.theme.palette(self.stage.tint()));
        let parents = keys.split_last().map_or(&[][..], |(_, parents)| parents);
        let written = ledger.written(parents, setting);
        let text = match setting.kind {
            Kind::Number(..) | Kind::Switch => value.to_owned(),
            Kind::Words(_) => listed(toggled(written, value)),
            Kind::Color | Kind::Ink | Kind::Inks => {
                if !value.contains('$') && Ink::parse(value).is_none() {
                    return;
                }
                let inks = placed(written, setting, stop, value);
                match inks.as_slice() {
                    [only] => code::quoted(only),
                    _ => listed(inks),
                }
            }
            _ if value.trim().is_empty() && !setting.needed => {
                self.untune(path);
                return;
            }
            _ => code::quoted(value),
        };
        self.rewrite(path, Some(&text));
    }

    pub(super) fn shade(&mut self, path: &str, stop: i32, color: slint::Color, strength: i32) {
        let color = rustyfy_theme::Color::from([color.red(), color.green(), color.blue()]);
        let value = if strength >= 100 {
            color.to_string()
        } else {
            format!("{color} {}%", strength.max(0))
        };
        self.tune(path, stop, &value);
    }

    pub(super) fn untune(&mut self, path: &str) {
        self.rewrite(path, None);
    }

    pub(super) fn grow(&mut self, path: &str) {
        let Some(draft) = &self.workshop.draft else {
            return;
        };
        let keys: Vec<&str> = path.split('.').collect();
        let snippet = code::SNIPPETS.iter().position(|snippet| {
            snippet
                .path
                .strip_suffix(&["+"])
                .is_some_and(|path| path == keys)
        });
        if let Some(snippet) = snippet.and_then(|index| code::SNIPPETS.get(index)) {
            let text = code::with_snippet(&draft.hand.text, snippet);
            self.replace(text, path);
            return;
        }
        let owned: Vec<String> = keys.iter().map(|key| (*key).to_owned()).collect();
        let Some((setting, parents)) = code::setting_at(&owned).zip(owned.split_last()) else {
            return;
        };
        let ledger = Ledger::new(&draft.hand.text, draft.theme.palette(self.stage.tint()));
        let mut inks = ledger.written(parents.1, setting);
        if inks.is_empty() {
            let usual = Ink::parse(setting.usual).map_or("panel", |_| setting.usual);
            inks.push(usual.to_owned());
        }
        inks.push(NEW_STOP.to_owned());
        self.rewrite(path, Some(&listed(inks)));
    }

    pub(super) fn drop_item(&mut self, path: &str, index: i32) {
        let (Some(draft), Ok(index)) = (&self.workshop.draft, usize::try_from(index)) else {
            return;
        };
        let keys: Vec<&str> = path.split('.').collect();
        let text = code::without_item(&draft.hand.text, &keys, index);
        self.replace(text, path);
    }

    fn rewrite(&mut self, path: &str, value: Option<&str>) {
        let Some(draft) = &self.workshop.draft else {
            return;
        };
        let keys: Vec<&str> = path.split('.').collect();
        let text = code::change(&draft.hand.text, &keys, value);
        self.replace(text, path);
    }

    fn replace(&mut self, text: String, path: &str) {
        let Some(draft) = &mut self.workshop.draft else {
            return;
        };
        if text == draft.hand.text {
            return;
        }
        let keys: Vec<&str> = path.split('.').collect();
        let caret = code::tree(&text)
            .at(&keys)
            .map_or(draft.hand.caret, |node| node.span.end);
        draft.change(code::Hand::new(text, caret), true);
        self.push_script();
        self.follow_text();
    }
}

fn toggled(mut words: Vec<String>, word: &str) -> Vec<String> {
    if let Some(place) = words.iter().position(|known| known == word) {
        words.remove(place);
    } else {
        words.push(word.to_owned());
    }
    words
}

fn placed(mut inks: Vec<String>, setting: &Setting, stop: i32, value: &str) -> Vec<String> {
    let index = usize::try_from(stop).unwrap_or_default();
    if let (Kind::Inks, Some(ink)) = (setting.kind, inks.get_mut(index)) {
        value.clone_into(ink);
        return inks;
    }
    vec![value.to_owned()]
}

fn listed(words: Vec<String>) -> String {
    let words: Vec<String> = words.iter().map(|word| code::quoted(word)).collect();
    format!("[{}]", words.join(", "))
}

#[cfg(test)]
mod tests {
    use rustyfy_theme::Theme;

    use super::*;

    fn tuner(text: &str, path: &str) -> Option<Tuner> {
        let keys: Vec<String> = path.split('.').map(str::to_owned).collect();
        let setting = code::setting_at(&keys)?;
        let theme = Theme::parse(text).unwrap_or_default();
        let (_, parents) = keys.split_last()?;
        Some(Ledger::new(text, theme.still()).tuner(parents, setting))
    }

    #[test]
    fn a_tuner_shows_what_is_written() {
        let text = r#"{ "name": "Essai", "shape": { "panels": 20 } }"#;
        let tuner = tuner(text, "shape.panels").unwrap_or_default();
        assert!(tuner.own);
        assert_eq!((tuner.number, tuner.value.as_str()), (20, "20 px"));
    }

    #[test]
    fn a_tuner_shows_the_usual_value_when_nothing_is_written() {
        let text = r#"{ "name": "Essai" }"#;
        let tuner = tuner(text, "shape.panels").unwrap_or_default();
        assert!(!tuner.own);
        assert_eq!(tuner.number, 8);
    }

    #[test]
    fn a_variable_keeps_its_name_and_shows_its_color() {
        let text = r##"{ "name": "Essai", "vars": { "ciel": "#102030" }, "zones": { "all": { "fill": "$ciel" } } }"##;
        let tuner = tuner(text, "zones.all.fill").unwrap_or_default();
        let stop = tuner.stops.row_data(0).unwrap_or_default();
        assert_eq!(stop.code, "$ciel");
        assert_eq!(stop.shade.to_argb_u8().blue, 0x30);
    }

    #[test]
    fn a_word_is_added_then_taken_away() {
        let once = toggled(Vec::new(), "album");
        assert_eq!(once, ["album"]);
        assert!(toggled(once, "album").is_empty());
    }
}
