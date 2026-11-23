//! A plugin's document as the host takes it: every node has an id, no two nodes share one, and the whole fits what a panel may hold.
//!
//! The builders of `ui` make a tree and leave the ids to a node that names none (`main.1`, `main.1.2`: its place under the root, counted from 1), because a plugin that
//! writes `ui.text("Hi")` has no name to give it and the protocol wants one for every node. `finish` makes them, refuses two nodes with one id (the protocol puts the second
//! in place of the first and says nothing), and then asks the very function that takes a panel's document (`tsp::panel::news`) whether the document fits, so that "inside
//! the budget" is what the host says and not a second count that could drift from it. What a plugin should name itself is every node that the person acts on (a button, a
//! field), for a made-up id is a place in the tree and moves when the tree does. An id that the plugin writes is held to the length of a panel's (`ID_BYTES`): a name is there
//! to be found again, and one that is longer is a mistake that is better told at the call than carried in every document.
//!
//! The root of a document is the node that `news` calls `main`, and an `id` on it is the name of the surface, as in a document that a program sends.

use std::collections::HashMap;

use serde_json::Value as Json;

use crate::plugin_proto::ERR_BAD_PARAMS;
use crate::tsp::MAX_DEPTH;
use crate::tsp::panel::{self, ID_BYTES, PANEL_NODES, PANEL_TEXT};

use super::DataCaps;
use super::told::{self, Told};

/// What a document may hold as it crosses between a VM and the host: room for a document at the budget (`PANEL_NODES` nodes, `PANEL_TEXT` bytes of words and a few
/// dozen values for each node) and for the deepest tree the protocol reads (two tables for each level of nodes, and some for what a property holds). A document that is
/// over the budget has to cross to be told so by the budget's own words, so these are not the budget: they stop a runaway table, and the budget is `news`'s.
pub fn caps() -> DataCaps {
    DataCaps { depth: 2 * MAX_DEPTH + 16, values: PANEL_NODES * 32, bytes: PANEL_TEXT + PANEL_NODES * 128 }
}

/// The name that `tsp::panel::news` gives the root node of a document that is a root node.
const ROOT: &str = "main";

/// The document with an id on every node, or why it is not taken. A document that has `ops` is the protocol's own low-level form, whose operations name their nodes, and is
/// only looked at by `news`.
pub fn finish(mut document: Json) -> Result<Json, Told> {
    let Some(root) = document.as_object() else {
        return Err(bad("a document is a node made with ui.* (ui.col{ ... }), or a table that has `ops`"));
    };
    if root.contains_key("ops") {
        return fit(document);
    }
    let surface = root.get("id").and_then(Json::as_str).filter(|id| !id.is_empty() && id.len() <= ID_BYTES).unwrap_or("panel").to_string();
    let mut walk = Walk { seen: HashMap::new() };
    walk.seen.insert(surface, "the panel itself".to_string());
    walk.seen.entry(ROOT.to_string()).or_insert_with(|| "the root".to_string());
    walk.node(&mut document, ROOT, &mut Vec::new())?;
    fit(document)
}

/// Whether the host takes the document as it is. The news that comes of it is not kept: the engine that sends a panel makes it again, with the pictures settled.
fn fit(document: Json) -> Result<Json, Told> {
    panel::news(&document).map_err(|refused| told::of_refused(&refused))?;
    Ok(document)
}

fn bad(words: impl Into<String>) -> Told {
    Told::new(ERR_BAD_PARAMS, words)
}

/// A node's place under the root as a person reads it: `child 2.1` is the first child of the second child of the root.
fn place(at: &[usize]) -> String {
    if at.is_empty() {
        return "the root".to_string();
    }
    format!("child {}", at.iter().map(usize::to_string).collect::<Vec<_>>().join("."))
}

/// The ids of the nodes that have been looked at, each with the place of the node that has it.
struct Walk {
    seen: HashMap<String, String>,
}

impl Walk {
    /// Looks at `node`, which has the id `id`, and at what is under it, and gives every child an id. `at` is the way down to `node`.
    fn node(&mut self, node: &mut Json, id: &str, at: &mut Vec<usize>) -> Result<(), Told> {
        // A bound for the recursion: `news` says the exact depth that is too deep, in the same words.
        if at.len() > MAX_DEPTH + 1 {
            return Err(bad(format!("deeper than {MAX_DEPTH} levels")));
        }
        let here = place(at);
        let Some(object) = node.as_object_mut() else {
            return Err(bad(format!("{here} is not a node")));
        };
        if !object.get("k").and_then(Json::as_str).is_some_and(|kind| !kind.is_empty()) {
            return Err(bad(format!("{here} has no kind")));
        }
        // A table with nothing in it crosses as an empty list, which is no properties at all.
        if matches!(object.get("p"), Some(Json::Array(items)) if items.is_empty()) {
            object.remove("p");
        }
        if !matches!(object.get("p"), None | Some(Json::Object(_))) {
            return Err(bad(format!("the properties of {here} are named entries")));
        }
        let Some(children) = object.get_mut("c") else {
            return Ok(());
        };
        let Some(children) = children.as_array_mut() else {
            return Err(bad(format!("the children of {here} are a list")));
        };
        for (index, child) in children.iter_mut().enumerate() {
            at.push(index + 1);
            let there = place(at);
            let Some(fields) = child.as_object_mut() else {
                return Err(bad(format!("{there} is not a node")));
            };
            let own = match fields.get("id") {
                None | Some(Json::Null) => format!("{id}.{}", index + 1),
                Some(Json::String(own)) if !own.is_empty() && own.len() <= ID_BYTES => own.clone(),
                Some(_) => return Err(bad(format!("the id of {there} is text of 1 to {ID_BYTES} bytes"))),
            };
            if let Some(first) = self.seen.get(&own) {
                return Err(bad(format!("two nodes have the id `{own}`: {first} and {there}")));
            }
            self.seen.insert(own.clone(), there);
            fields.insert("id".to_string(), Json::String(own.clone()));
            self.node(child, &own, at)?;
            at.pop();
        }
        Ok(())
    }
}
