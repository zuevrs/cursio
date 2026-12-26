//! Where the error is: the element of a window's tree that says one.
//!
//! The tree is what the window's own program wrote, which anyone may have written, so what is in it is compared with and never believed: an element is found by its
//! role or by words it holds, and only its `ref` (a word the backend made up for that one frame) leaves this file. Nothing of a name, a title or a value is said, sent
//! on or kept.

use serde_json::{Map, Value};

/// The most elements looked at, and the deepest: a window that has more than this is not read past it.
pub(super) const MOST_NODES: usize = 5_000;
pub(super) const MOST_DEPTH: usize = 40;

/// The longest `ref` that is taken, in characters, as the boundary takes one.
const MOST_REF: usize = 200;

/// Roles that are an alert by what they are, with the platform's prefix and capitals left off.
const ALERT_ROLES: &[&str] = &["alert", "alertdialog", "errormessage"];

/// What an element says of itself, where the words of an error may be.
const TEXT_KEYS: &[&str] = &["name", "title", "value", "description", "text"];

/// Stems of the words that say there is an error.
const ERROR_WORDS: &[&str] = &["error", "failed", "failure", "fatal", "exception", "ошибк", "сбой", "не удалось"];

/// The element that is the error, and how many there were of its kind.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Found {
    pub reference: String,
    pub candidates: usize,
}

/// The first alert of the tree, or the first element whose words say an error when there is no alert, and how many there are of that kind. `None` when nothing in
/// the tree says one or what does has no `ref` to be pointed at.
pub(super) fn error_in(tree: &Value) -> Option<Found> {
    let mut stack = vec![(tree, 0_usize)];
    let mut visited = 0_usize;
    // By kind: 0 is an element whose words say an error, 1 is an alert.
    let mut first: [Option<String>; 2] = [None, None];
    let mut count = [0_usize; 2];
    while let Some((node, depth)) = stack.pop() {
        visited += 1;
        if visited > MOST_NODES {
            break;
        }
        let Some(map) = node.as_object() else { continue };
        if let (Some(kind), Some(reference)) = (kind_of(map), reference_of(map)) {
            count[kind] += 1;
            if first[kind].is_none() {
                first[kind] = Some(reference);
            }
        }
        if depth < MOST_DEPTH
            && let Some(children) = map.get("children").and_then(Value::as_array)
        {
            // Pushed backwards, so that the first child is the first looked at.
            stack.extend(children.iter().rev().map(|child| (child, depth + 1)));
        }
    }
    let kind = if first[1].is_some() { 1 } else { 0 };
    first[kind].take().map(|reference| Found { reference, candidates: count[kind] })
}

/// What kind of an error element it is, if it is one.
fn kind_of(map: &Map<String, Value>) -> Option<usize> {
    if let Some(role) = map.get("role").and_then(Value::as_str) {
        let role = crate::fold::lower(role);
        if ALERT_ROLES.contains(&role.trim_start_matches("ax")) {
            return Some(1);
        }
    }
    let says_error = TEXT_KEYS.iter().filter_map(|key| map.get(*key).and_then(Value::as_str)).any(|text| {
        let text = crate::fold::lower(text);
        ERROR_WORDS.iter().any(|word| text.contains(*word))
    });
    says_error.then_some(0)
}

/// The `ref` of an element, as the boundary would take it: one line of words, not empty, not long.
fn reference_of(map: &Map<String, Value>) -> Option<String> {
    let reference = map.get("ref")?.as_str()?;
    let fit = !reference.trim().is_empty() && reference.chars().count() <= MOST_REF && !reference.chars().any(char::is_control);
    fit.then(|| reference.to_string())
}

/// Resolve in accessibility order. Incomplete trees cannot prove uniqueness.
pub(super) fn target(tree: &Value, role: &str, name: &str, ordinal: Option<usize>) -> Result<String, super::choice::Miss> {
    use super::choice::Miss;
    let mut stack = vec![(tree, 0usize)];
    let mut visited = 0;
    let mut matches = Vec::new();
    let mut references = std::collections::HashSet::new();
    while let Some((node, depth)) = stack.pop() {
        visited += 1;
        let map = node.as_object().ok_or(Miss::Ambiguous)?;
        if let Some(reference) = reference_of(map)
            && !references.insert(reference)
        {
            return Err(Miss::Ambiguous);
        }
        let actual = crate::fold::lower(node["role"].as_str().unwrap_or_default());
        let fits = if role == "error" {
            kind_of(map).is_some()
        } else {
            actual.trim_start_matches("ax") == role
        };
        if fits && (name.is_empty() || ["name", "title", "label"].iter().any(|key| {
            node[*key].as_str().is_some_and(|label| super::grammar::words(label).join(" ") == name)
        })) {
            matches.push(reference_of(map).ok_or(Miss::Ambiguous)?);
        }
        if let Some(value) = map.get("children") {
            let children = value.as_array().ok_or(Miss::Ambiguous)?;
            if (!children.is_empty() && depth >= MOST_DEPTH) || visited + stack.len() + children.len() > MOST_NODES {
                return Err(Miss::Ambiguous);
            }
            stack.extend(children.iter().rev().map(|child| (child, depth + 1)));
        }
    }
    super::choice::select(matches, ordinal)
}
