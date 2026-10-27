//! What a window tells a program that speaks the protocol itself, which omp does: the events of the protocol's own text
//! (`pi-wire/src/tsp.ts`, `TspEvent`), each one message `e`. They are not `NATIVE`'s private `pointer`, `key` and `edit`, which
//! only a program that listed `tsp-native-1` reads: omp reads `action`, `select`, `activate`, `toggle` and `focus`, and its query
//! lists `edit`, `undo` and `send`, which is how a program says that it applies those (`APPLIES`).
//!
//! Nothing here knows of the window: bytes out, so that all of it is tested as plain functions. The window decides when a
//! gesture is one of these (`Hears`), and these say what it is told as.

use super::{Surface, wire};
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
}

/// A node that names what a click on it does (`actions.click`) was clicked, and what it names is the program's own: the message `action`
/// with that name, which the program reads as the button it drew (omp's Hide, Note, Skip and Submit are this).
pub fn action(sf: &str, id: &str, act: &str) -> Vec<u8> {
    wire('e', &json!({ "ev": "action", "sf": sf, "id": id, "act": act }))
}

/// What a click on node `id` of `surface` that names `act` says to the program, as its own event; `None` where the click is not the
/// program's to be told. The names that the protocol itself gives a meaning (`toggle`, `copy`, `open`, `zoom`, `select`, `activate`)
/// are what the terminal does or has events of their own for, and are never told as an action; every other name is the program's.
pub fn pointer(surface: &Surface, id: &str, act: &str) -> Option<Vec<u8>> {
    surface.nodes.get(id)?;
    match act {
        "toggle" | "copy" | "open" | "zoom" | "select" | "activate" => None,
        other => Some(action(&surface.id, id, other)),
    }
}
