//! A stand-in for the Thread's agent: what a real one asks of the boundary, in the order it asks it, with nothing of a model in it.
//!
//! It looks before it does anything and reads the tree, never a picture. It names an element by what it is and what it is in, never by a `ref` of an
//! older look or a place on the screen, and it keeps what it did by those names. On a fresh build it looks again and finds in what it sees now what
//! each kept step meant; that choice is the agent's own, and the controller only refuses what is wrong however the agent chose. Every request goes through
//! the one `Controller`, and each is written down with its answer.

use super::bench::{Bench, by, value_of};
use crate::screen::attended::Grant;
use serde_json::{Value, json};
use std::cell::RefCell;

/// One thing to do, or one that was done: the element by what it is and what it is in, and the action.
#[derive(Clone, Debug, PartialEq)]
pub struct Step {
    pub selector: Value,
    pub action: Value,
}

/// What the agent saw when it looked: the tree, and the frame to act on.
pub struct Look {
    pub frame: Value,
    pub tree: Value,
}

/// What a run of steps found in the window when it was done.
#[derive(Debug)]
pub struct Finding {
    /// The steps as they were made on that build, named as that build names them.
    pub steps: Vec<Step>,
    /// What the status line says.
    pub status: String,
    /// What the Name field holds.
    pub field: String,
}

impl Finding {
    /// Whether the status line names what was typed.
    pub fn names(&self, typed: &str) -> bool {
        self.status.contains(typed)
    }

    /// Whether the field still holds what was typed.
    pub fn keeps(&self, typed: &str) -> bool {
        self.field == typed
    }
}

/// Why a run stopped before its end.
#[derive(Debug)]
pub enum Stop {
    /// The boundary said no to the step (counted from 0) with this reply.
    Refused { step: usize, reply: Value },
    /// Nothing in what the agent sees now is what the step meant, so it did not do it.
    Lost { step: usize },
}

/// One request the agent made.
#[derive(Clone, Debug)]
pub struct Call {
    pub op: &'static str,
    /// `ok`, or the code of the refusal.
    pub answer: String,
    /// Whether the answer carried a picture of the window. The agent reads trees, and asks for no picture.
    pub picture: bool,
}

/// The names under which an answer could carry a picture of the window: version 1 has none, and what would be added is measured by these.
const PICTURE_KEYS: [&str; 4] = ["picture", "image", "screenshot", "png"];

fn carries_a_picture(reply: &Value) -> bool {
    let has = |node: &Value| node.as_object().is_some_and(|map| PICTURE_KEYS.iter().any(|key| map.contains_key(*key)));
    has(reply) || has(&reply["evidence"])
}

pub struct Agent<'a> {
    bench: &'a Bench,
    thread: String,
    calls: RefCell<Vec<Call>>,
}

/// An element of a tree and the elements around it, outermost first.
struct Element {
    role: String,
    name: String,
    within: Vec<(String, String)>,
}

impl Element {
    fn selector(&self) -> Value {
        let within: Vec<(&str, &str)> = self.within.iter().map(|(role, name)| (role.as_str(), name.as_str())).collect();
        by(&self.role, &self.name, &within)
    }

    /// Whether it is what the selector says: the role and the name, and every element the selector says it is in.
    fn fits(&self, selector: &Value) -> bool {
        let said = |key: &str| selector[key].as_str().unwrap_or_default().to_string();
        let around = selector["within"].as_array().cloned().unwrap_or_default();
        self.role == said("role")
            && self.name == said("name")
            && around.iter().all(|one| {
                self.within.iter().any(|(role, name)| one["role"].as_str() == Some(role) && one["name"].as_str() == Some(name))
            })
    }
}

/// Every element of a tree, with what it is in. The window itself is not one of them.
fn elements(tree: &Value) -> Vec<Element> {
    fn walk(node: &Value, around: &mut Vec<(String, String)>, found: &mut Vec<Element>) {
        for child in node["children"].as_array().map(Vec::as_slice).unwrap_or_default() {
            let role = child["role"].as_str().unwrap_or_default().to_string();
            let name = child["name"].as_str().unwrap_or_default().to_string();
            found.push(Element { role: role.clone(), name: name.clone(), within: around.clone() });
            around.push((role, name));
            walk(child, around, found);
            around.pop();
        }
    }
    let mut found = Vec::new();
    walk(tree, &mut Vec::new(), &mut found);
    found
}

/// The element of this tree that a kept selector means, named as this tree names it: the one that is exactly that, or else the one of the same kind
/// whose name has that name in it ("Save" in "Save changes"). More than one, or none, is no answer: the agent does not guess between them.
fn meant(kept: &Value, tree: &Value) -> Option<Value> {
    let all = elements(tree);
    let exact: Vec<&Element> = all.iter().filter(|element| element.fits(kept)).collect();
    if exact.len() == 1 {
        return Some(exact[0].selector());
    }
    if !exact.is_empty() {
        return None;
    }
    let role = kept["role"].as_str()?;
    let name = kept["name"].as_str()?.to_lowercase();
    let like: Vec<&Element> = all.iter().filter(|element| element.role == role && element.name.to_lowercase().contains(&name)).collect();
    (like.len() == 1).then(|| like[0].selector())
}

impl<'a> Agent<'a> {
    pub fn new(bench: &'a Bench, thread: &str) -> Agent<'a> {
        Agent { bench, thread: thread.to_string(), calls: RefCell::new(Vec::new()) }
    }

    /// Makes the request and writes down what it was and how it was answered.
    fn noted(&self, op: &'static str, call: impl FnOnce() -> Value) -> Value {
        let reply = call();
        let answer = if reply["ok"] == true { "ok".to_string() } else { reply["code"].as_str().unwrap_or("no").to_string() };
        self.calls.borrow_mut().push(Call { op, answer, picture: carries_a_picture(&reply) });
        reply
    }

    /// Every request made so far, in order.
    pub fn calls(&self) -> Vec<Call> {
        self.calls.borrow().clone()
    }

    /// Looks at the lent window: the tree and the frame to act on, or the refusal as it came.
    pub fn look(&self, grant: &Grant) -> Result<Look, Value> {
        let reply = self.noted("preview", || self.bench.look(&self.thread, grant));
        if reply["ok"] != true {
            return Err(reply);
        }
        Ok(Look { frame: reply["frame"].clone(), tree: reply["tree"].clone() })
    }

    /// Points at an element after a look, and nothing else.
    pub fn show(&self, grant: &Grant, selector: Value) -> Value {
        match self.look(grant) {
            Ok(look) => self.noted("show", || self.bench.show(&self.thread, grant, &look.frame, selector)),
            Err(reply) => reply,
        }
    }

    /// One action on one element, on what a look showed: the answer as it came.
    pub fn act(&self, grant: &Grant, look: &Look, selector: Value, action: Value) -> Value {
        self.noted("act", || self.bench.work(&self.thread, grant, &look.frame, selector, action))
    }

    /// One action on one element after a look of its own: the answer as it came.
    pub fn work(&self, grant: &Grant, selector: Value, action: Value) -> Value {
        match self.look(grant) {
            Ok(look) => self.act(grant, &look, selector, action),
            Err(reply) => reply,
        }
    }

    /// Does the steps in order, a fresh look before each, and reads the window when they are done. A step is done on what it means in the look just taken,
    /// which on another build is not what it was called on the one it was kept from.
    pub fn run(&self, grant: &Grant, steps: &[Step]) -> Result<Finding, Stop> {
        let mut made = Vec::new();
        for (at, step) in steps.iter().enumerate() {
            let look = self.look(grant).map_err(|reply| Stop::Refused { step: at, reply })?;
            let selector = meant(&step.selector, &look.tree).ok_or(Stop::Lost { step: at })?;
            let reply = self.act(grant, &look, selector.clone(), step.action.clone());
            if reply["ok"] != true {
                return Err(Stop::Refused { step: at, reply });
            }
            made.push(Step { selector, action: step.action.clone() });
        }
        let look = self.look(grant).map_err(|reply| Stop::Refused { step: steps.len(), reply })?;
        Ok(Finding {
            steps: made,
            status: value_of(&look.tree, "Status").unwrap_or_default(),
            field: value_of(&look.tree, "Name").unwrap_or_default(),
        })
    }

    /// Reproduces what the fixture's defect is about: the name is typed, saved, and the window is read.
    pub fn reproduce(&self, grant: &Grant, typed: &str) -> Result<Finding, Stop> {
        self.run(
            grant,
            &[
                Step { selector: json!({ "role": "textfield", "name": "Name" }), action: json!({ "kind": "type", "text": typed }) },
                Step { selector: json!({ "role": "button", "name": "Save" }), action: json!("click") },
            ],
        )
    }
}
