use super::lexer::{Kind, Span, lex};
use super::tree::{Content, Entry, Node};
use super::{Edit, tree};

pub const STEP: &str = "  ";

pub fn change(text: &str, path: &[&str], value: Option<&str>) -> String {
    let root = tree(text);
    let edit = match value {
        Some(value) => insertion(text, &root, path, value),
        None => removal(text, &root, path),
    };
    edit.map_or_else(|| text.to_owned(), |edit| edit.apply(text))
}

pub fn insertion(text: &str, root: &Node, path: &[&str], value: &str) -> Option<Edit> {
    if let Some(node) = root.at(path) {
        return Some(Edit {
            span: node.span,
            text: value.to_owned(),
        });
    }
    let known = (0..path.len())
        .rev()
        .find(|depth| root.at(&path[..*depth]).is_some())?;
    let group = root.at(&path[..known])?;
    let missing = &path[known..];
    Some(added(text, group, missing, value))
}

fn added(text: &str, group: &Node, keys: &[&str], value: &str) -> Edit {
    let Some(last) = group.entries().last() else {
        let indent = indent(text, group.span.start);
        let deeper = format!("{indent}{STEP}");
        return Edit {
            span: group.span,
            text: format!("{{\n{deeper}{}\n{indent}}}", nested(keys, value, &deeper)),
        };
    };
    let end = last.value.span.end;
    let rest = text.get(end..group.span.end).unwrap_or_default();
    let comma = comma_after(text, end);
    let from = comma.map_or(end, |comma| comma + 1);
    if !rest.contains('\n') {
        return Edit {
            span: Span::new(end, from),
            text: format!(", {}", nested(keys, value, "")),
        };
    }
    let indent = indent(text, last.key_span.start);
    let line_end = text[from..]
        .find('\n')
        .map_or(text.len(), |length| from + length);
    let line_end = line_end.min(group.span.end - 1);
    let note = text[from..line_end].trim_end();
    let ending = if comma.is_some() { "," } else { "" };
    Edit {
        span: Span::new(end, from + note.len()),
        text: format!(",{note}\n{indent}{}{ending}", nested(keys, value, &indent)),
    }
}

fn nested(keys: &[&str], value: &str, indent: &str) -> String {
    match keys {
        [] => value.to_owned(),
        [key] => format!("\"{key}\": {value}"),
        [key, rest @ ..] => {
            let deeper = format!("{indent}{STEP}");
            format!(
                "\"{key}\": {{\n{deeper}{}\n{indent}}}",
                nested(rest, value, &deeper)
            )
        }
    }
}

pub fn removal(text: &str, root: &Node, path: &[&str]) -> Option<Edit> {
    let (key, parents) = path.split_last()?;
    let group = root.at(parents)?;
    let entries = group.entries();
    if entries.len() == 1 && !parents.is_empty() && group.entry(key).is_some() {
        return removal(text, root, parents);
    }
    let index = entries.iter().position(|entry| entry.key == *key)?;
    Some(Edit {
        span: whole(text, entries, index)?,
        text: String::new(),
    })
}

pub fn without_item(text: &str, path: &[&str], index: usize) -> String {
    let root = tree(text);
    let Some(Content::List(items)) = root.at(path).map(|node| &node.content) else {
        return text.to_owned();
    };
    if items.len() <= 1 {
        return change(text, path, None);
    }
    let (Some(item), before) = (items.get(index), index.checked_sub(1)) else {
        return text.to_owned();
    };
    let span = match (
        before.and_then(|index| items.get(index)),
        items.get(index + 1),
    ) {
        (Some(before), _) => Span::new(before.span.end, item.span.end),
        (None, Some(after)) => Span::new(item.span.start, after.span.start),
        (None, None) => item.span,
    };
    let edit = Edit {
        span,
        text: String::new(),
    };
    edit.apply(text)
}

fn whole(text: &str, entries: &[Entry], index: usize) -> Option<Span> {
    let entry = entries.get(index)?;
    let (mut start, mut end) = (entry.key_span.start, entry.value.span.end);
    let comma = comma_after(text, end);
    if let Some(comma) = comma {
        end = comma + 1;
    }
    let line = text[..start].rfind('\n').map_or(0, |end| end + 1);
    let alone = text[line..start].trim().is_empty();
    let after = text[end..].find('\n').map_or(text.len(), |end_| end + end_);
    let ends = text[end..after].trim().is_empty();
    let last = index + 1 == entries.len();
    if last && let Some(before) = index.checked_sub(1).and_then(|index| entries.get(index)) {
        start = before.value.span.end;
    } else if alone && ends {
        start = line;
        end = (after + 1).min(text.len());
    } else {
        end += text[end..].len() - text[end..].trim_start_matches(' ').len();
    }
    Some(Span::new(start, end))
}

fn comma_after(text: &str, end: usize) -> Option<usize> {
    lex(text.get(end..)?)
        .iter()
        .find(|token| token.kind != Kind::Comment)
        .filter(|token| token.kind == Kind::Comma)
        .map(|token| end + token.span.start)
}

pub fn indent(text: &str, place: usize) -> String {
    let start = text[..place].rfind('\n').map_or(0, |end| end + 1);
    text[start..place]
        .chars()
        .take_while(|letter| *letter == ' ' || *letter == '\t')
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEXT: &str = "{\n  \"name\": \"a\", // moi\n  \"shape\": { \"gap\": 8 },\n  \"colors\": {\n    \"text\": \"#ffffff\" // blanc\n  }\n}\n";

    #[test]
    fn a_known_setting_is_replaced_in_place() {
        let changed = change(TEXT, &["shape", "gap"], Some("12"));
        assert_eq!(changed, TEXT.replace("8 }", "12 }"));
    }

    #[test]
    fn new_settings_follow_the_style_around_them() {
        let changed = change(TEXT, &["shape", "rows"], Some("60"));
        assert!(changed.contains("{ \"gap\": 8, \"rows\": 60 }"));
        let changed = change(TEXT, &["colors", "accent"], Some("\"#ff0000\""));
        assert!(
            changed.contains("\"#ffffff\", // blanc\n    \"accent\": \"#ff0000\"\n  }"),
            "{changed}"
        );
        let changed = change(TEXT, &["zones", "all", "blur"], Some("20"));
        assert!(
            changed.ends_with(
                "  },\n  \"zones\": {\n    \"all\": {\n      \"blur\": 20\n    }\n  }\n}\n"
            ),
            "{changed}"
        );
        assert_eq!(
            change("{}", &["font"], Some("\"x\"")),
            "{\n  \"font\": \"x\"\n}"
        );
    }

    #[test]
    fn removed_settings_leave_no_trace() {
        let changed = change(TEXT, &["shape", "gap"], None);
        assert!(!changed.contains("shape"), "{changed}");
        assert!(changed.contains("// moi\n  \"colors\""), "{changed}");
        let changed = change(TEXT, &["colors", "text"], None);
        assert_eq!(
            changed,
            "{\n  \"name\": \"a\", // moi\n  \"shape\": { \"gap\": 8 }\n}\n"
        );
        let two = change(TEXT, &["shape", "rows"], Some("60"));
        assert_eq!(change(&two, &["shape", "rows"], None), TEXT);
        assert_eq!(
            change(&two, &["shape", "gap"], None),
            TEXT.replace("\"gap\": 8", "\"rows\": 60")
        );
    }

    #[test]
    fn items_leave_their_list() {
        let text = "{ \"a\": { \"b\": [1, 2, 3] } }";
        let without = |index| without_item(text, &["a", "b"], index);
        assert!(without(0).contains("[2, 3]"));
        assert!(without(1).contains("[1, 3]"));
        assert!(without(2).contains("[1, 2]"));
        assert_eq!(without(7), text);
        assert_eq!(without_item("{\"a\":[1]}", &["a"], 0), "{}");
    }

    #[test]
    fn trailing_commas_are_kept() {
        let changed = change("{\n  \"a\": 1,\n}", &["b"], Some("2"));
        assert_eq!(changed, "{\n  \"a\": 1,\n  \"b\": 2,\n}");
    }
}
