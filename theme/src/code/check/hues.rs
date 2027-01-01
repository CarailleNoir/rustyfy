use super::Checker;
use crate::code::lexer::Span;
use crate::code::tree::{Content, Node};
use crate::code::words::{closest, fold};
use crate::colors::DEEPEST;
use crate::{Color, Ink, RECIPES, Tone};

const HUES: [(&str, u32); 40] = [
    ("rouge", 0xe5_39_35),
    ("red", 0xe5_39_35),
    ("bleu", 0x1e_88_e5),
    ("blue", 0x1e_88_e5),
    ("vert", 0x43_a0_47),
    ("green", 0x43_a0_47),
    ("jaune", 0xfd_d8_35),
    ("yellow", 0xfd_d8_35),
    ("orange", 0xfb_8c_00),
    ("rose", 0xec_40_7a),
    ("pink", 0xec_40_7a),
    ("violet", 0x8e_24_aa),
    ("purple", 0x8e_24_aa),
    ("mauve", 0xb3_9d_db),
    ("lavande", 0xc5_b3_f0),
    ("noir", 0x00_00_00),
    ("black", 0x00_00_00),
    ("blanc", 0xff_ff_ff),
    ("white", 0xff_ff_ff),
    ("gris", 0x80_80_80),
    ("gray", 0x80_80_80),
    ("grey", 0x80_80_80),
    ("marron", 0x6d_4c_41),
    ("brown", 0x6d_4c_41),
    ("turquoise", 0x26_c6_da),
    ("cyan", 0x00_bc_d4),
    ("magenta", 0xd8_1b_60),
    ("or", 0xff_c1_07),
    ("gold", 0xff_c1_07),
    ("argent", 0xc0_c4_cc),
    ("silver", 0xc0_c4_cc),
    ("bordeaux", 0x7b_1e_3a),
    ("marine", 0x0d_2b_57),
    ("navy", 0x0d_2b_57),
    ("corail", 0xff_7f_6a),
    ("saumon", 0xff_9e_80),
    ("menthe", 0x8c_e0_c0),
    ("olive", 0x82_8a_2c),
    ("beige", 0xe8_dc_c4),
    ("indigo", 0x3f_51_b5),
];

pub fn named(text: &str) -> Vec<(&'static str, Color)> {
    let text = fold(text);
    HUES.iter()
        .filter(|(name, _)| name.starts_with(text.as_str()))
        .map(|(name, color)| (*name, Color(*color)))
        .collect()
}

pub fn repaired(written: &str) -> Option<String> {
    let text = written.trim();
    if let Some(color) = hue(text) {
        return Some(color.to_string());
    }
    let digits = text.trim_start_matches('#');
    let hexadecimal = !digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_hexdigit());
    if hexadecimal && digits.len() == 3 {
        let doubled: String = digits.chars().flat_map(|digit| [digit, digit]).collect();
        return Some(format!("#{doubled}"));
    }
    if hexadecimal && matches!(digits.len(), 6 | 8) {
        let (color, share) = digits.split_at(6);
        let share = u16::from_str_radix(share, 16)
            .ok()
            .map(|share| format!(" {}%", share * 100 / 255));
        return Some(format!("#{color}{}", share.unwrap_or_default()));
    }
    if let Some(channels) = text
        .strip_prefix("rgb(")
        .or_else(|| text.strip_prefix("rgba("))
    {
        let channels: Vec<u8> = channels
            .split([',', ')', ' '])
            .filter_map(|channel| channel.trim().parse().ok())
            .take(3)
            .collect();
        let channels: [u8; 3] = channels.try_into().ok()?;
        return Some(Color::from(channels).to_string());
    }
    if Ink::parse(&format!("{text}%")).is_some() {
        return Some(format!("{text}%"));
    }
    if let Some((written, dose)) = text.rsplit_once(' ') {
        let number: u16 = dose.trim_end_matches('%').parse().ok()?;
        let shade = Ink::parse(written)
            .map(|_| written.to_owned())
            .or_else(|| repaired(written))?;
        return Some(format!("{shade} {}%", number.min(100)));
    }
    closest(text, Tone::NAMES.iter().map(|(name, _)| *name)).map(str::to_owned)
}

fn hue(text: &str) -> Option<Color> {
    let text = fold(text);
    HUES.iter()
        .find(|(name, _)| *name == text)
        .map(|(_, color)| Color(*color))
}

impl Checker<'_> {
    pub(super) fn refuse_color(&mut self, span: Span, written: &str) {
        let called = |name: &str| RECIPES.iter().find(|recipe| recipe.name == name);
        let mut names = written.rsplit('(').skip(1).map(|before| {
            let start = before.rfind([',', ' ']).map_or(0, |comma| comma + 1);
            before[start..].trim()
        });
        let outer = written.split('(').next().unwrap_or_default().trim();
        let name = names.find(|name| called(name).is_none()).unwrap_or(outer);
        let recipe = called(name);
        if let Some(recipe) = recipe.filter(|_| written.contains('(')) {
            let message = format!("cette fonction s’écrit {}", recipe.shape);
            self.refuse(span, &message, None);
            return;
        }
        if written.contains('(') && !written.starts_with("rgb") {
            let known = closest(name, RECIPES.iter().map(|recipe| recipe.name));
            let names: Vec<&str> = RECIPES.iter().map(|recipe| recipe.name).collect();
            let message = known.map_or_else(
                || format!("« {name} » n’existe pas, fonctions : {}", names.join(", ")),
                |right| format!("« {name} » n’existe pas, tu voulais écrire « {right} » ?"),
            );
            self.refuse(span, &message, None);
            return;
        }
        match repaired(written) {
            Some(right) => {
                let message = format!("« {written} » n’est pas une couleur, essaie « {right} »");
                self.refuse_word(span, &message, &right);
            }
            None => self.refuse(
                span,
                &format!(
                    "« {written} » n’est pas une couleur, écris #rrvvbb ou un nom comme accent"
                ),
                None,
            ),
        }
    }

    pub(super) fn cycles(&mut self) {
        let Some(colors) = self.root.entry("colors") else {
            return;
        };
        for entry in colors.value.entries() {
            let Some(tone) = Tone::parse(&entry.key) else {
                continue;
            };
            if self.depth(&colors.value, tone, 0) > DEEPEST {
                self.refuse(
                    entry.value.span,
                    "cette couleur tourne en rond, ou en suit trop d’autres",
                    None,
                );
                return;
            }
        }
    }

    fn depth(&self, colors: &Node, tone: Tone, below: usize) -> usize {
        if below > DEEPEST {
            return below;
        }
        let written = colors
            .entry(&tone.to_string())
            .map(|entry| self.expanded(&entry.value));
        let Some(Content::Text(text)) = written.map(|node| node.content) else {
            return below;
        };
        Ink::parse(&text).map_or(below, |ink| {
            ink.tones()
                .filter(|tone| !matches!(tone, Tone::Plain(_) | Tone::Cover))
                .map(|tone| self.depth(colors, tone, below + 1))
                .max()
                .unwrap_or(below)
        })
    }
}
