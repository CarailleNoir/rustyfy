use super::lexer::{Kind, lex};

const STEP: &str = "  ";

pub fn quoted(text: &str) -> String {
    serde_json::to_string(text).unwrap_or_default()
}

pub fn format(text: &str) -> String {
    let tokens = lex(text);
    let mut out = String::with_capacity(text.len());
    let mut depth = 0_usize;
    let mut before: Option<Kind> = None;
    let mut end = 0;
    for token in tokens {
        let between = text.get(end..token.span.start).unwrap_or_default();
        let lines = between.matches('\n').count();
        let closes = matches!(token.kind, Kind::Close | Kind::CloseList);
        if closes {
            depth = depth.saturating_sub(1);
        }
        let opened = matches!(before, Some(Kind::Open | Kind::OpenList));
        let hugged = before.is_none() || (opened && closes && lines == 0);
        if !hugged && before == Some(Kind::Comment) && lines == 0 && !out.ends_with("*/") {
            line(&mut out, depth);
        } else if !hugged && lines > 0 && token.kind != Kind::Comma && token.kind != Kind::Colon {
            if lines > 1 && !closes && !opened {
                out.push('\n');
            }
            line(&mut out, depth);
        } else if !hugged && spaced(before, token.kind) {
            out.push(' ');
        }
        out.push_str(token.span.of(text).trim_end());
        if matches!(token.kind, Kind::Open | Kind::OpenList) {
            depth += 1;
        }
        before = Some(token.kind);
        end = token.span.end;
    }
    if !out.is_empty() {
        out.push('\n');
    }
    out
}

fn line(out: &mut String, depth: usize) {
    let kept = out.trim_end_matches(' ').len();
    out.truncate(kept);
    out.push('\n');
    for _ in 0..depth {
        out.push_str(STEP);
    }
}

fn spaced(before: Option<Kind>, next: Kind) -> bool {
    let clings = matches!(next, Kind::Comma | Kind::Colon | Kind::CloseList);
    !clings && before != Some(Kind::OpenList)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_messy_file_is_tidied_and_keeps_its_notes() {
        let messy = "{\"name\":\"a\",   // moi\n\n\n      \"shape\" :{\"gap\":8},\n\"zones\":{\n\"all\":{}\n},\"x\":[ 1,2 ]\n}";
        let clean = "{ \"name\": \"a\", // moi\n\n  \"shape\": { \"gap\": 8 },\n  \"zones\": {\n    \"all\": {}\n  }, \"x\": [1, 2]\n}\n";
        assert_eq!(format(messy), clean);
        assert_eq!(format(clean), clean);
    }
}
