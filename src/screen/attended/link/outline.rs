//! The tree of a window as the Mac says it, lines of text, read into elements.
//!
//! The Mac's adapter gives the tree it read as the outline that `cursio screen tree` prints: one element to a line, two spaces for each level, `[12] AXButton "Save"`,
//! then ` = "value"` where it has one that is not protected, `enabled` or `disabled`, `focused`, and where it is (which is dropped here: a place is never given on).
//! The number is the element's own handle, the one a request names it by. This reads that text into the nested elements of the controller's tree, with the number
//! as `ref`. A line that is not an element is not read, and one that cannot be read is left out and counted with the elements that the outline itself left out.

use crate::screen::tree::{MOST_TREE_DEPTH, MOST_TREE_ELEMENTS};
use serde_json::{Map, Value, json};

/// The most lines that are looked at: the outline has at most `MOST_TREE_ELEMENTS` elements and a line to say what it left out.
const MOST_LINES: usize = MOST_TREE_ELEMENTS + 8;

/// The most digits of an element's number.
const MOST_DIGITS: usize = 6;

/// The native snapshot numbers its entries from one. Keep the spelling used by
/// the selector as well, so two different handles cannot select the same node.
pub(super) fn handle(number: &str) -> Option<usize> {
    if number.len() > MOST_DIGITS || !matches!(number.as_bytes().first(), Some(b'1'..=b'9')) {
        return None;
    }
    number.parse().ok().filter(|index| *index <= MOST_TREE_ELEMENTS)
}

/// The elements of the outline as one tree. With more than one element at the top, they are the children of a window that has the title it was given; with none,
/// there is no tree.
pub fn parse(text: &str, title: &str) -> Option<Value> {
    let mut flat: Vec<(usize, Map<String, Value>)> = Vec::new();
    let mut left_out = 0usize;
    let mut handles = std::collections::HashSet::new();
    for line in text.lines().take(MOST_LINES) {
        if let Some(count) = left_out_by(line) {
            left_out = left_out.saturating_add(count);
        } else if let Some((index, level, element)) = element_of(line) {
            // Neither label can safely identify a repeated handle. A new
            // preview starts with a new set, even after a broken reply.
            if !handles.insert(index) {
                return None;
            }
            flat.push((level, element));
        } else if !line.trim().is_empty() && line.trim() != "no elements" {
            left_out = left_out.saturating_add(1);
        }
    }
    if flat.is_empty() {
        return None;
    }
    let mut roots = nest(flat);
    let mut tree = if roots.len() == 1 { roots.remove(0) } else { json!({ "role": "window", "name": title, "children": roots }) };
    if left_out > 0
        && let Some(map) = tree.as_object_mut()
    {
        map.insert("omitted".to_string(), json!(left_out));
    }
    Some(tree)
}

/// What the outline said it left out: `... (12 more elements left out)`.
fn left_out_by(line: &str) -> Option<usize> {
    line.strip_prefix("... (")?.split_once(' ')?.0.parse().ok()
}

/// One element line: its level (from the indent) and the element.
fn element_of(line: &str) -> Option<(usize, usize, Map<String, Value>)> {
    let body = line.trim_start_matches(' ');
    let level = (line.len() - body.len()) / 2;
    let (number, rest) = body.strip_prefix('[')?.split_once(']')?;
    let index = handle(number)?;
    let rest = rest.strip_prefix(' ')?;
    let (role, mut rest) = rest.split_once(' ').unwrap_or((rest, ""));
    if role.is_empty() {
        return None;
    }
    let mut node = Map::new();
    node.insert("ref".to_string(), json!(number));
    node.insert("role".to_string(), json!(role));
    if role.to_ascii_lowercase().contains("securetextfield") {
        node.insert("secure".to_string(), json!(true));
    }
    if let Some(after) = rest.strip_prefix('"') {
        let (label, more) = quoted(after);
        if !label.is_empty() {
            node.insert("name".to_string(), json!(label));
        }
        rest = more.trim_start();
    }
    if let Some(after) = rest.strip_prefix("= \"") {
        let (value, more) = quoted(after);
        node.insert("value".to_string(), json!(value));
        rest = more.trim_start();
    }
    for word in rest.split(' ') {
        match word {
            "enabled" => {
                node.insert("enabled".to_string(), json!(true));
            }
            "disabled" => {
                node.insert("enabled".to_string(), json!(false));
            }
            "focused" => {
                node.insert("focused".to_string(), json!(true));
            }
            "scroll" if cfg!(all(windows, feature = "windows-automation")) => {
                node.insert("scrollable".to_string(), json!(true));
            }
            _ => break,
        }
    }
    Some((index, level, node))
}

/// Text up to the closing quote, where a quote inside it is written `\"`, and what comes after. Text that never closes (a label that ends in a backslash does that,
/// for the outline does not double it) is a label as far as it goes: the element keeps its number and its role, which is what a request names it by.
fn quoted(text: &str) -> (String, &str) {
    let mut out = String::new();
    let mut chars = text.char_indices();
    while let Some((at, letter)) = chars.next() {
        match letter {
            '\\' if text[at + 1..].starts_with('"') => {
                out.push('"');
                chars.next();
            }
            '"' => return (out, &text[at + 1..]),
            other => out.push(other),
        }
    }
    (out, "")
}

/// The elements nested by their levels. A level is never more than one below the element before it, and never deeper than the outline goes.
fn nest(flat: Vec<(usize, Map<String, Value>)>) -> Vec<Value> {
    let mut roots: Vec<Value> = Vec::new();
    let mut open: Vec<(usize, Map<String, Value>, Vec<Value>)> = Vec::new();
    for (level, node) in flat {
        let level = level.min(open.last().map_or(0, |(above, _, _)| above + 1)).min(MOST_TREE_DEPTH);
        while open.last().is_some_and(|(above, _, _)| *above >= level) {
            close(&mut open, &mut roots);
        }
        open.push((level, node, Vec::new()));
    }
    while !open.is_empty() {
        close(&mut open, &mut roots);
    }
    roots
}

/// The last open element is done: it goes with its children into the one above it, or is a root.
fn close(open: &mut Vec<(usize, Map<String, Value>, Vec<Value>)>, roots: &mut Vec<Value>) {
    let Some((_, mut node, children)) = open.pop() else { return };
    if !children.is_empty() {
        node.insert("children".to_string(), Value::Array(children));
    }
    let done = Value::Object(node);
    match open.last_mut() {
        Some((_, _, siblings)) => siblings.push(done),
        None => roots.push(done),
    }
}
