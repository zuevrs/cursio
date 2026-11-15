//! What a window tells a program that speaks the protocol itself, which omp does: the events of the protocol's own text
//! (`pi-wire/src/tsp.ts`, `TspEvent`), each one message `e`. They are not `NATIVE`'s private `pointer`, `key` and `edit`, which
//! only a program that listed `tsp-native-1` reads: omp reads `action`, `select`, `activate`, `toggle`, `focus`, and its query
//! lists `edit`, `undo` and `send`, which is how a program says that it applies those (`APPLIES`).
//!
//! Nothing here knows of the window: bytes out, so that all of it is tested as plain functions. The window decides when a
//! gesture is one of these (`Hears`), and these say what it is told as.

use super::{Input, Surface, SurfaceNode, wire};
use serde_json::{Value, json};

/// The features of a query that only a program which applies the protocol's own events lists: omp's query lists all three. A program
/// that lists none of them (a stand-in that speaks the older, smaller dialect) is told what was done as the keys of its own screen.
pub(super) const APPLIES: [&str; 3] = ["edit", "undo", "send"];

/// Which of the `features` of a query this window answers to, once each and in the order of `APPLIES`: no more is kept than the three
/// names that are looked for, however long the program's list is.
pub(super) fn applies_of(features: Option<&Value>) -> Vec<String> {
    let listed = features.and_then(Value::as_array);
    APPLIES.into_iter().filter(|name| listed.is_some_and(|all| all.iter().any(|f| f.as_str() == Some(name)))).map(str::to_string).collect()
}

/// How a program is told what the person did in the document it drew.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hears {
    /// As the keys of its own screen, which is all a program that says nothing of itself is known to read.
    Keys,
    /// As this build's own messages (`NATIVE`): a plugin's panel always, a program that listed it.
    Native,
    /// As the protocol's own events: a program that says it applies them (`APPLIES`) and reads what is said to its surface.
    Protocol,
}

impl Surface {
    /// Whether the program that opened this surface reads the protocol's own events of a window: it reads what is said to it
    /// (`listen`) and listed one of the features that such a program lists.
    pub(crate) fn hears_events(&self) -> bool {
        self.listen && !self.applies.is_empty()
    }

    /// Whether the program listed `feature` (`edit`, `undo` or `send`) and reads what is said to it: only then is it told that kind of event.
    pub(crate) fn applies_to(&self, feature: &str) -> bool {
        self.listen && self.applies.iter().any(|listed| listed == feature)
    }
}

/// A node that names what a click on it does (`actions.click`) was clicked, and what it names is the program's own: the message `action`
/// with that name, which the program reads as the button it drew (omp's Hide, Note, Skip and Submit are this).
pub fn action(sf: &str, id: &str, act: &str) -> Vec<u8> {
    wire('e', &json!({ "ev": "action", "sf": sf, "id": id, "act": act }))
}

/// A row of a list, or a tab of a strip, was chosen (`select`), or taken (`activate`): `id` is the list or the strip and `item` the key
/// of the row or the id of the tab.
pub fn choice(sf: &str, id: &str, item: &str, taken: bool) -> Vec<u8> {
    wire('e', &json!({ "ev": if taken { "activate" } else { "select" }, "sf": sf, "id": id, "item": item }))
}

/// A node that folds was folded or opened: `collapsed` is what it is now, which the program holds from then on.
pub fn toggle(sf: &str, id: &str, collapsed: bool) -> Vec<u8> {
    wire('e', &json!({ "ev": "toggle", "sf": sf, "id": id, "collapsed": collapsed }))
}

/// The person clicked into an `editor` or an `input`: the program may move its own keyboard focus there, or keep it where it is.
pub fn focus(sf: &str, id: &str) -> Vec<u8> {
    wire('e', &json!({ "ev": "focus", "sf": sf, "id": id }))
}

/// A prompt, whole, for the composer `id`: the program submits it as it does what is typed and entered, with no keys made up.
pub fn send(sf: &str, id: &str, text: &str) -> Vec<u8> {
    wire('e', &json!({ "ev": "send", "sf": sf, "id": id, "text": text }))
}

/// What was written in a field, as the program applies it: `[from, to)` of the text it has (UTF-16 units) is replaced by `text` and the
/// caret goes to `cursor`. `len` is the length, in the same units, of the text that the window saw: where the program holds another,
/// the edit is stale and it says so by sending its own text again. `None` for anything that is not an edit.
pub fn edit(sf: &str, input: &Input, len: usize) -> Option<Vec<u8>> {
    let Input::Edit { id, at, removed, inserted, cursor, .. } = input else { return None };
    Some(wire('e', &json!({ "ev": "edit", "sf": sf, "id": id, "from": at, "to": at + removed, "text": inserted, "cursor": cursor, "len": len })))
}

/// Whether the window moves what it draws: `reduce` is true for someone who asked the system, or the file, for less motion. It is about
/// the window and not about a surface, so it carries none.
pub fn motion(reduce: bool) -> Vec<u8> {
    wire('e', &json!({ "ev": "motion", "reduce": reduce }))
}

/// What a window is to say of motion now, if anything: it has said `told` (how many surfaces had been opened, and whether it reduced)
/// and now `opened` have been (`Doc::opened`) and it `reduce`s or not. It says it for each surface that is new, since a program that
/// began again has not heard, and again when the answer changed. Nothing is said while no surface is open.
pub fn motion_due(told: Option<(u64, bool)>, opened: u64, reduce: bool) -> Option<bool> {
    (opened > 0 && told != Some((opened, reduce))).then_some(reduce)
}

/// Whether the window is dark: omp's own `theme` event (`{ ev: "theme", dark }`). The hello says it too, and says `true` for every window, since
/// it is answered in the server, which has no window and no look of its own; so this is the word that a light window gives, and the one that a
/// person who turns the look over gives while a surface is open. It is about the window and not about a surface, so it carries none.
pub fn theme(dark: bool) -> Vec<u8> {
    wire('e', &json!({ "ev": "theme", "dark": dark }))
}

/// What a window is to say of its look now, if anything: it has said `told` (how many surfaces had been opened, and whether it was dark) and now
/// `opened` have been (`Doc::opened`) and it is `dark` or not. The rule of `motion_due`: for each surface that is new, since a program that began
/// again has not heard, and again when the look changed. Nothing is said while no surface is open.
pub fn theme_due(told: Option<(u64, bool)>, opened: u64, dark: bool) -> Option<bool> {
    (opened > 0 && told != Some((opened, dark))).then_some(dark)
}

/// What `node` says that a click on it does (`actions.click`), when it says.
fn click(node: &SurfaceNode) -> Option<&str> {
    node.props.get("actions")?.get("click")?.as_str().filter(|act| !act.is_empty())
}

/// The key that a program names a row of `list` by, in `select` and in the `selected` of its list: the row's own `key` when it has one,
/// else the end of its id after the id of the list and one `/` or `.` (`ask/q0/option:1` in `ask/q0` is `option:1`). A row whose id does
/// not begin with the list's is named by the whole id, which is all that is known of it.
fn key_of<'a>(list: &str, id: &'a str, node: &'a SurfaceNode) -> &'a str {
    let own = node.props.get("key").and_then(Value::as_str).filter(|key| !key.is_empty());
    own.or_else(|| id.strip_prefix(list).and_then(|rest| rest.strip_prefix(['/', '.'])).filter(|key| !key.is_empty())).unwrap_or(id)
}

/// A click on row `row` of the list `list`: `select`, or `activate` where the row or the list names that as what a click does.
pub fn row_clicked(surface: &Surface, list: &str, row: &str) -> Option<Vec<u8>> {
    let (held, node) = (surface.nodes.get(list)?, surface.nodes.get(row)?);
    let taken = click(node) == Some("activate") || click(held) == Some("activate");
    Some(choice(&surface.id, list, key_of(list, row, node), taken))
}

/// A click on tab `tab` of the strip `tabs`: `select`, or `activate` where the strip names that as what a click does.
pub fn tab_clicked(surface: &Surface, tabs: &str, tab: &str) -> Option<Vec<u8>> {
    let node = surface.nodes.get(tabs)?;
    Some(choice(&surface.id, tabs, tab, click(node) == Some("activate")))
}

/// What a click on node `id` of `surface` that names `act` says to the program, as its own event; `None` where the click is not the
/// program's to be told. The names that the protocol itself gives a meaning are told as the events of those: `select` and `activate`
/// for a row of a list, `toggle` for what folds (with what it becomes). `copy`, `open` and `zoom` are the terminal's own and the program is
/// not told; every other name is the program's, and is told as an `action`.
pub fn pointer(surface: &Surface, id: &str, act: &str) -> Option<Vec<u8>> {
    let node = surface.nodes.get(id)?;
    match act {
        "select" | "activate" => {
            // Only a row of a list is chosen. A node that names `select` or `activate` and is no such row (a strip, the list itself, an item
            // that stands alone) has no list to say it for: the rows of a strip and of a list are told by their own clicks (`row_clicked`,
            // `tab_clicked`), and a click on the whole of one says nothing more.
            let list = node.parent.as_deref().filter(|parent| surface.nodes.get(*parent).is_some_and(|held| held.kind == "list"))?;
            (node.kind == "item").then(|| choice(&surface.id, list, key_of(list, id, node), act == "activate"))
        }
        "toggle" => {
            let collapsed = node.props.get("collapsed").and_then(Value::as_bool).unwrap_or(false);
            Some(toggle(&surface.id, id, !collapsed))
        }
        "copy" | "open" | "zoom" => None,
        other => Some(action(&surface.id, id, other)),
    }
}
