//! JSON that a tool printed, read for the Thread that folds it (b1695, Tern 0.9.7's `json` element). A result that is ONE object or list is shown as lines that each stand for one entry: a shut object or list is a
//! single line with its first entries in it, and a press on the line opens it to the lines of its own entries, each shut again. The rules are here and need no window; `chat_ui/json_tree.rs` draws the lines.
//!
//! What is folded is bounded in every way, so that no result can make a Thread slow: a text of more than `MOST_BYTES` is left to the plain lines, a container opens to `MOST_ENTRIES` of its entries and says how
//! many it left out, a tree goes `MOST_DEPTH` down, and no more than `MOST_LINES` lines are made. The keys stay in the order that the tool wrote them (`serde_json` keeps it).

use serde_json::Value;

/// The most that a text may be and still be read as JSON.
pub const MOST_BYTES: usize = 256 * 1024;
/// The least that a text is worth folding: under it the plain line says it as well as a fold would.
pub const LEAST_BYTES: usize = 40;
/// How deep a tree opens; a container below this is a line that does not open.
pub const MOST_DEPTH: usize = 12;
/// How many entries of one container are lines of their own before the rest is said as a count.
pub const MOST_ENTRIES: usize = 60;
/// The most lines that one tree makes.
pub const MOST_LINES: usize = 400;
/// How many characters a line says of a container, and of a string.
const PREVIEW: usize = 64;
const TEXT: usize = 96;
/// How many characters a string or a number says of itself inside the preview of a container.
const BRIEF: usize = 24;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Object,
    Array,
    Text,
    Number,
    Flag,
    Null,
}

/// One line of a tree.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    /// Where the entry is, by the places on the way from the root (`$`, `$/1`, `$/1/0`): what a press is told by, and what says whether the line is open.
    pub path: String,
    pub depth: usize,
    /// The key that the entry stands under, or its place in a list; none for the root.
    pub label: Option<String>,
    pub kind: Kind,
    /// What the line says of the value: a value that is no container as it is, a container as its first entries.
    pub said: String,
    /// How many entries a container holds; none for a value that is not one.
    pub count: Option<usize>,
    /// A container with entries, and not too deep: it may be opened.
    pub opens: bool,
    pub open: bool,
    /// A line that stands for entries that were left out (`MOST_ENTRIES`): how many.
    pub rest: Option<usize>,
}

/// The value that `text` is when it is ONE object or ONE list and is worth folding; none for anything else.
pub fn parse(text: &str) -> Option<Value> {
    let text = text.trim();
    if text.len() < LEAST_BYTES || text.len() > MOST_BYTES {
        return None;
    }
    let shaped = (text.starts_with('{') && text.ends_with('}')) || (text.starts_with('[') && text.ends_with(']'));
    if !shaped {
        return None;
    }
    let value: Value = serde_json::from_str(text).ok()?;
    let entries = match &value {
        Value::Object(map) => map.len(),
        Value::Array(list) => list.len(),
        _ => 0,
    };
    (entries > 0).then_some(value)
}

/// The most lines that a result is set out over (`spread`): what a window holds whole of what a tool printed is no more than this (`acp::transcript::WHOLE_HEAD` and `WHOLE_TAIL`), and the most that a
/// line of it may be, which is what a card holds of a line (`acp::transcript::MOST_LINE`).
pub const MOST_SPREAD_LINES: usize = 240;
pub const MOST_SPREAD_LINE: usize = 160;
/// How many letters of a string are kept in a result that is set out: a longer one is cut where a card would cut its line, and says so with `\u{2026}`.
pub const MOST_STRING: usize = 96;

/// A text that is ONE object or list on ONE line, set out over lines the way a person writes it: two spaces for each level, one entry on a line, `key: value` with the one space, and nothing in a number, a word of
/// the syntax or a short string touched. A string of more than `MOST_STRING` letters is cut at a whole letter and ends in `\u{2026}`, as the line of a card that held it would have ended, and what follows it is
/// not lost with it. None for any other text, for one that is already lines, and for one that would be more than `MOST_SPREAD_LINES` lines or hold a line of more than `MOST_SPREAD_LINE` characters: such a
/// result stays as it was, and a window folds only what it holds whole.
pub fn spread(text: &str) -> Option<String> {
    let text = text.trim();
    if text.contains(['\n', '\r']) {
        return None;
    }
    parse(text)?;
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len() * 2);
    let mut depth = 0usize;
    let mut at = 0;
    let break_line = |out: &mut String, depth: usize| {
        out.push('\n');
        out.extend(std::iter::repeat_n(' ', depth * 2));
    };
    while at < chars.len() {
        let ch = chars[at];
        at += 1;
        match ch {
            '"' => {
                let end = string_end(&chars, at)?;
                out.push('"');
                push_cut(&mut out, &chars[at..end]);
                out.push('"');
                at = end + 1;
            }
            '{' | '[' => {
                out.push(ch);
                let close = if ch == '{' { '}' } else { ']' };
                let next = chars[at..].iter().position(|next| !next.is_whitespace()).map(|skip| at + skip);
                match next {
                    Some(next) if chars[next] == close => {
                        out.push(close);
                        at = next + 1;
                    }
                    _ => {
                        depth += 1;
                        break_line(&mut out, depth);
                    }
                }
            }
            '}' | ']' => {
                depth = depth.saturating_sub(1);
                break_line(&mut out, depth);
                out.push(ch);
            }
            ',' => {
                out.push(ch);
                break_line(&mut out, depth);
            }
            ':' => out.push_str(": "),
            space if space.is_whitespace() => {}
            other => out.push(other),
        }
        if out.len() > MOST_BYTES * 4 {
            return None;
        }
    }
    let fits = out.lines().count() <= MOST_SPREAD_LINES && out.lines().all(|line| line.chars().count() <= MOST_SPREAD_LINE);
    // What was made is JSON again, and says the same of the top: a cut that fell inside a letter made of several (an escape that stands for one half of a letter) is no result.
    (fits && serde_json::from_str::<Value>(&out).is_ok()).then_some(out)
}

/// Where the string that begins at `from` (the place after its opening quote) ends: the place of its closing quote.
fn string_end(chars: &[char], from: usize) -> Option<usize> {
    let mut at = from;
    while at < chars.len() {
        match chars[at] {
            '\\' => at += 2,
            '"' => return Some(at),
            _ => at += 1,
        }
    }
    None
}

/// How many characters of `content` (the inside of a string, escapes as they were written) the unit at `at` is: an escape is one unit (`\n`, `\u00e9`, and the two escapes that make one letter of
/// a pair), and any other character is one.
fn unit_len(content: &[char], at: usize) -> usize {
    if content[at] != '\\' {
        return 1;
    }
    if content.get(at + 1) != Some(&'u') {
        return 2;
    }
    let code = |from: usize| content.get(from..from + 4).and_then(|hex| u32::from_str_radix(&hex.iter().collect::<String>(), 16).ok());
    let pair = code(at + 2).is_some_and(|first| (0xd800..0xdc00).contains(&first)) && content.get(at + 6) == Some(&'\\') && content.get(at + 7) == Some(&'u');
    if pair { 12 } else { 6 }
}

/// The inside of a string as it was written, or as much of it as `MOST_STRING` units, then `\u{2026}`.
fn push_cut(out: &mut String, content: &[char]) {
    let (mut at, mut units) = (0, 0);
    while at < content.len() {
        if units == MOST_STRING {
            let kept: String = content[..at].iter().collect();
            let whole: String = content.iter().collect();
            out.push_str(crate::graphemes::head(&whole, kept.chars().count()));
            out.push('\u{2026}');
            return;
        }
        at += unit_len(content, at).min(content.len() - at);
        units += 1;
    }
    out.extend(content);
}

/// The lines of the tree of `root`, from the top; `is_open` says whether the container at a path is open (the root is asked about as `$`).
pub fn lines(root: &Value, is_open: &dyn Fn(&str) -> bool) -> Vec<Line> {
    let mut out = Vec::new();
    push(root, "$".to_string(), 0, None, is_open, &mut out);
    out
}

fn push(value: &Value, path: String, depth: usize, label: Option<String>, is_open: &dyn Fn(&str) -> bool, out: &mut Vec<Line>) {
    if out.len() >= MOST_LINES {
        return;
    }
    let (kind, count) = match value {
        Value::Object(map) => (Kind::Object, Some(map.len())),
        Value::Array(list) => (Kind::Array, Some(list.len())),
        Value::String(_) => (Kind::Text, None),
        Value::Number(_) => (Kind::Number, None),
        Value::Bool(_) => (Kind::Flag, None),
        Value::Null => (Kind::Null, None),
    };
    let opens = count.is_some_and(|count| count > 0) && depth < MOST_DEPTH;
    let open = opens && is_open(&path);
    out.push(Line { path: path.clone(), depth, label, kind, said: preview(value), count, opens, open, rest: None });
    if !open {
        return;
    }
    match value {
        Value::Object(map) => {
            for (at, (key, child)) in map.iter().enumerate().take(MOST_ENTRIES) {
                push(child, format!("{path}/{at}"), depth + 1, Some(key.clone()), is_open, out);
            }
            left_out(map.len(), &path, depth + 1, out);
        }
        Value::Array(list) => {
            for (at, child) in list.iter().enumerate().take(MOST_ENTRIES) {
                push(child, format!("{path}/{at}"), depth + 1, Some(at.to_string()), is_open, out);
            }
            left_out(list.len(), &path, depth + 1, out);
        }
        _ => {}
    }
}

/// The line that says how many entries a container did not open to.
fn left_out(len: usize, path: &str, depth: usize, out: &mut Vec<Line>) {
    if len > MOST_ENTRIES && out.len() < MOST_LINES {
        out.push(Line { path: format!("{path}/more"), depth, label: None, kind: Kind::Null, said: String::new(), count: None, opens: false, open: false, rest: Some(len - MOST_ENTRIES) });
    }
}

/// What a line says of a value: a value that is no container, as JSON says it (a string cut where it is long), and a container as its first entries (`{ id: 7, name: "x", … }`).
pub fn preview(value: &Value) -> String {
    match value {
        Value::Object(map) if map.is_empty() => "{}".to_string(),
        Value::Array(list) if list.is_empty() => "[]".to_string(),
        Value::Object(map) => inline(map.iter().map(|(key, child)| format!("{key}: {}", brief(child))), "{ ", " }"),
        Value::Array(list) => inline(list.iter().map(brief), "[ ", " ]"),
        other => scalar(other, TEXT),
    }
}

/// A value inside the preview of a container: a container is only its brackets.
fn brief(value: &Value) -> String {
    match value {
        Value::Object(map) if map.is_empty() => "{}".to_string(),
        Value::Array(list) if list.is_empty() => "[]".to_string(),
        Value::Object(_) => "{\u{2026}}".to_string(),
        Value::Array(_) => "[\u{2026}]".to_string(),
        other => scalar(other, BRIEF),
    }
}

/// A string, a number, a flag or null as JSON writes it, a string cut at `most` characters (at a whole letter: `graphemes::head`) with the cut said.
fn scalar(value: &Value, most: usize) -> String {
    match value {
        Value::String(text) => {
            let written = serde_json::to_string(text).unwrap_or_default();
            let inner = written.strip_prefix('"').and_then(|rest| rest.strip_suffix('"')).unwrap_or(&written);
            if inner.chars().count() > most {
                format!("\"{}\u{2026}\"", crate::graphemes::head(inner, most))
            } else {
                written
            }
        }
        other => crate::graphemes::head(&other.to_string(), most).to_string(),
    }
}

/// The parts of a container one after the other, from `open` to `close`, for as long as `PREVIEW` has room; where it has not the last thing said is `\u{2026}`.
fn inline(parts: impl Iterator<Item = String>, open: &str, close: &str) -> String {
    let mut said = String::from(open);
    let mut first = true;
    for part in parts {
        let used = said.chars().count() + close.chars().count() + if first { 0 } else { 2 };
        let room = PREVIEW.saturating_sub(used);
        if part.chars().count() > room {
            if first {
                said.push_str(crate::graphemes::head(&part, room.saturating_sub(1)));
                said.push('\u{2026}');
            } else {
                said.push_str(", \u{2026}");
            }
            said.push_str(close);
            return said;
        }
        if !first {
            said.push_str(", ");
        }
        said.push_str(&part);
        first = false;
    }
    said.push_str(close);
    said
}

#[cfg(test)]
mod tests;
