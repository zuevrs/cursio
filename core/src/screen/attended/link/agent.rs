//! The agent's door: what the agent's adapter asks of the core, put into the controller's words and back.
//!
//! The agent's adapter reads what an agent said, holds the frames it gave it, and asks "the core" for the window's own part: a tree, a pointing, an act, a pause.
//! The core is the controller. The adapter calls the host's `ask`, which is `Door::ask`: it takes the Thread the adapter wrote (the host composed the request, and
//! the agent could not say it), finds who is at that Thread (the host said so when it bound it), and asks the controller as that Thread's agent or bot. A Thread the
//! host did not bind is refused, except that taking power away (`pause`, `stop`) needs no one's leave.
//!
//! What the adapter says and the controller does not: an element by its `id` (the controller's `ref`: the window's own handle for the element, alone), `press`
//! (`click`), `set_value` (`type`), `explain` (not carried: the person's question is in the controller's words and in no one else's), `image` as bounds (a picture
//! asked for: the bounds go on to the controller, which keeps the picture to them) and `mask`. What the controller says and the adapter needs: a tree as
//! `{window, generation, frame, root}` with an `id` on every element.
//! `replay` is the adapter's own (it makes a recipe and asks nothing), `select` has no word in the controller yet, and a picture of a frame that
//! has protected elements in it is not asked for: the controller has no mask to give, and the adapter would not give such a picture on.

use crate::screen::attended::{Asker, Caller, Code, Controller, Op, Receipt, Refusal, Response, VERSION};
use crate::unpoisoned::Locked as _;
use serde_json::{Map, Value, json};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

/// The keys of what the agent's adapter asks of the core.
const CORE_KEYS: [&str; 12] = ["v", "op", "thread", "lease", "window", "generation", "frame", "scope", "selector", "action", "image", "mask"];

/// The keys that go on as they are: the host's own context and the scope.
const PLAIN_KEYS: [&str; 8] = ["v", "op", "thread", "lease", "window", "generation", "frame", "scope"];

/// The one door of the agent's adapter to the controller.
pub struct Door {
    controller: Arc<Controller>,
    /// Who is at each Thread that the host bound: a person (the agent asks as itself) or nobody (a bot, which prepares and never acts).
    threads: Mutex<HashMap<String, Caller>>,
}

impl Door {
    pub fn new(controller: Arc<Controller>) -> Door {
        Door { controller, threads: Mutex::new(HashMap::new()) }
    }

    /// The host binds a Thread, and says whether a person is at it. Nothing an agent says reaches this.
    pub fn bind(&self, thread: &str, a_person_is_at_it: bool) {
        let caller = if a_person_is_at_it { Caller::Agent } else { Caller::Bot };
        self.threads.locked().insert(thread.to_string(), caller);
    }

    /// The host lets go of a Thread that ended.
    pub fn unbind(&self, thread: &str) {
        self.threads.locked().remove(thread);
    }

    /// One request of the agent's adapter, and the controller's answer in the adapter's words.
    pub fn ask(&self, request: &Value) -> Value {
        match self.pass(request) {
            Ok(answer) => answer,
            Err(refusal) => refused(&refusal),
        }
    }

    /// The adapter's word on a picture that the controller offered for `thread` (`evidence.receipt` is its id): the controller's own `receipt`, which hears a word for an offer of the lease
    /// that is the Thread's now and nothing else. It is no request and no op: the adapter says it of what it did, and nothing that an agent says reaches it. Whether the word was news.
    pub fn receipt(&self, thread: &str, id: &str, said: Receipt) -> bool {
        self.controller.receipt(thread, id, said)
    }

    fn pass(&self, request: &Value) -> Result<Value, Refusal> {
        let Value::Object(said) = request else { return Err(bad("a request is an object")) };
        if let Some(key) = said.keys().find(|key| !CORE_KEYS.contains(&key.as_str())) {
            return Err(bad(format!("the door has no key `{key}`")));
        }
        if said.get("v").and_then(Value::as_u64) != Some(VERSION) {
            return Err(bad("v is 1"));
        }
        let op = said.get("op").and_then(Value::as_str).and_then(Op::parse).ok_or_else(|| bad("a request has an op"))?;
        let thread = said.get("thread").and_then(Value::as_str).ok_or_else(|| bad("the Thread is the host's to say, and it said none"))?;
        let caller = self.caller_of(thread, op)?;
        let asked = translate(op, said)?;
        let answer = self.controller.handle(&Asker::new(thread, caller), &Value::Object(asked));
        Ok(told(&answer))
    }

    fn caller_of(&self, thread: &str, op: Op) -> Result<Caller, Refusal> {
        match self.threads.locked().get(thread) {
            Some(caller) => Ok(*caller),
            // Taking power away needs no one's leave; asking for any is for a Thread that the host bound.
            None if matches!(op, Op::Pause | Op::Stop) => Ok(Caller::Agent),
            None => Err(Refusal::new(Code::NotConnected, "this Thread is not bound to the screen control")),
        }
    }
}

fn bad(reason: impl Into<String>) -> Refusal {
    Refusal::new(Code::BadRequest, reason)
}

/// The adapter's way of saying a refusal.
fn refused(refusal: &Refusal) -> Value {
    json!({ "ok": false, "reason": refusal.reason, "evidence": { "code": refusal.code.word() } })
}

// ---- the request: the adapter's words into the controller's ---------------------------------------------------

fn translate(op: Op, said: &Map<String, Value>) -> Result<Map<String, Value>, Refusal> {
    if op == Op::Replay {
        return Err(bad("a replay is made ready by the agent's adapter and asks nothing of the window: look at the new window, then act step by step"));
    }
    let mut out = Map::new();
    for key in PLAIN_KEYS {
        if let Some(value) = said.get(key) {
            out.insert(key.to_string(), value.clone());
        }
    }
    if let Some(selector) = said.get("selector") {
        out.insert("selector".to_string(), selector_of(selector)?);
    }
    // A show points and does nothing: what the agent would do to the element is not for the window.
    if let (Some(action), true) = (said.get("action"), op != Op::Show) {
        out.insert("action".to_string(), action_of(action)?);
    }
    if let Some(image) = said.get("image") {
        let Value::Object(bound) = image else { return Err(bad("an image is a bound on a picture")) };
        if said.get("mask").and_then(Value::as_array).is_some_and(|ids| !ids.is_empty()) {
            return Err(Refusal::new(Code::Protected, "the window has a protected field that a picture would show: the tree says what is in it"));
        }
        out.insert("image".to_string(), bound_of(bound));
    }
    Ok(out)
}

/// The bound that the agent's adapter put on a picture, as the controller reads it, so that a backend cuts to it and a picture of more is not given on. Where the adapter
/// said none (or one that is not a size and a weight), the picture is asked for as it is and is kept to the controller's own limits alone.
fn bound_of(said: &Map<String, Value>) -> Value {
    let number = |key: &str| said.get(key).and_then(Value::as_u64).filter(|number| *number >= 1);
    match (number("max_side").and_then(|side| u32::try_from(side).ok()), number("max_bytes")) {
        (Some(side), Some(bytes)) => json!({ "max_side": side, "max_bytes": bytes }),
        _ => json!(true),
    }
}

fn selector_of(selector: &Value) -> Result<Value, Refusal> {
    let Value::Object(said) = selector else { return Err(bad("a selector is an object")) };
    if let Some(key) = said.keys().find(|key| !["id", "role", "name", "index"].contains(&key.as_str())) {
        return Err(bad(format!("a selector has no key `{key}`")));
    }
    // The element that the adapter found in the frame it gave: the window's own handle for it, alone.
    if let Some(id) = said.get("id") {
        return Ok(json!({ "ref": id }));
    }
    let mut out = Map::new();
    for key in ["role", "name"] {
        if let Some(value) = said.get(key) {
            out.insert(key.to_string(), value.clone());
        }
    }
    if let Some(index) = said.get("index") {
        out.insert("nth".to_string(), index.clone());
    }
    Ok(Value::Object(out))
}

fn action_of(action: &Value) -> Result<Value, Refusal> {
    let Value::Object(said) = action else { return Err(bad("an action is an object")) };
    if let Some(key) = said.keys().find(|key| !["kind", "value", "explain"].contains(&key.as_str())) {
        return Err(bad(format!("an action has no key `{key}`")));
    }
    let kind = said.get("kind").and_then(Value::as_str).ok_or_else(|| bad("an action has a kind"))?;
    match kind {
        "press" => Ok(json!({ "kind": "click" })),
        "focus" => Ok(json!({ "kind": "focus" })),
        "press_key" => match said.get("value").and_then(Value::as_str) {
            Some(key) if crate::screen::attended_guard::canonical_key(key) => Ok(json!({"kind":"key","keys":[key]})),
            _ => Err(bad("unsupported chord")),
        },
        "wait" => match said.get("value").and_then(Value::as_str).and_then(|ms| ms.parse::<u64>().ok()) {
            Some(ms @ 50..=3000) => Ok(json!({"kind":"wait","ms":ms})),
            _ => Err(bad("invalid wait")),
        },
        "scroll" => match said.get("value").and_then(Value::as_str) {
            Some("up") => Ok(json!({ "kind": "scroll", "lines": -1 })),
            Some("down") => Ok(json!({ "kind": "scroll", "lines": 1 })),
            _ => Err(bad("scroll takes up or down")),
        },
        "set_value" => match said.get("value").and_then(Value::as_str) {
            Some(text) => Ok(json!({ "kind": "type", "text": text })),
            None => Err(bad("set_value has a value")),
        },
        other => Err(bad(format!("`{other}` is not an action that the window control offers an agent yet"))),
    }
}

// ---- the answer: the controller's words into the adapter's ----------------------------------------------------

fn told(answer: &Value) -> Value {
    let said = Response::of(answer);
    let mut evidence = match &said.evidence {
        Some(Value::Object(map)) => map.clone(),
        _ => Map::new(),
    };
    // The controller uses process facts when granting a lease. Only the app and title
    // describe the window to the agent. Leave unexpected keys for same_share to reject.
    if let Some(Value::Object(window)) = evidence.get_mut("window") {
        if window.get("pid").is_some_and(Value::is_u64) {
            window.remove("pid");
        }
        if window.get("bundle").is_some_and(|bundle| bundle.is_null() || bundle.is_string()) {
            window.remove("bundle");
        }
    }
    if let Some(code) = said.code {
        evidence.insert("code".to_string(), json!(code.word()));
    }
    let mut out = Map::new();
    out.insert("ok".to_string(), json!(said.ok));
    out.insert("reason".to_string(), json!(said.reason));
    if let (true, Some(tree)) = (said.ok, &said.tree) {
        match agent_tree(tree, &said) {
            Some(tree) => {
                out.insert("tree".to_string(), tree);
            }
            None => return refused(&Refusal::new(Code::Failed, "the window gave a tree that no agent can read: it has no frame, or no element has a handle")),
        }
    }
    if !evidence.is_empty() {
        out.insert("evidence".to_string(), Value::Object(evidence));
    }
    Value::Object(out)
}

/// A tree as the agent's adapter reads it: the window, the generation and the frame it is of, and its elements with an `id` each.
fn agent_tree(tree: &Value, said: &Response) -> Option<Value> {
    let (window, generation, frame) = (said.window.as_ref()?, said.generation.as_ref()?, said.frame.as_ref()?);
    let root = element(tree, true)?;
    Some(json!({ "window": window, "generation": generation, "frame": frame, "root": root }))
}

/// One element, with its handle as `id`. An element that has none cannot be named, so it is left out; the root of a tree needs none (it is the window).
fn element(value: &Value, root: bool) -> Option<Value> {
    let map = value.as_object()?;
    let id = match map.get("ref").and_then(Value::as_str) {
        Some(handle) => handle.to_string(),
        None if root => "root".to_string(),
        None => return None,
    };
    let mut out = Map::new();
    out.insert("id".to_string(), json!(id));
    for key in ["role", "name", "value", "secure", "protected", "enabled", "focused", "checked", "selected", "omitted", "truncated"] {
        if let Some(said) = map.get(key) {
            out.insert(key.to_string(), said.clone());
        }
    }
    if cfg!(all(windows, feature = "windows-automation")) && map.get("scrollable") == Some(&Value::Bool(true)) {
        out.insert("scrollable".into(), Value::Bool(true));
    }
    if let Some(children) = map.get("children") {
        let children = children.as_array()?;
        let kept: Vec<Value> = children.iter().filter_map(|child| element(child, false)).collect();
        // Preserve the fact that a branch was lost without exposing its contents.
        if kept.len() != children.len() {
            out.insert("truncated".into(), Value::Bool(true));
        }
        if !kept.is_empty() {
            out.insert("children".to_string(), Value::Array(kept));
        }
    }
    Some(Value::Object(out))
}

#[cfg(any(test, test_support))]
#[test]
fn vertical_steps_are_explicit_and_bounded() {
    for (direction, count) in [("up", -1), ("down", 1)] {
        assert_eq!(action_of(&json!({"kind":"scroll", "value":direction})).unwrap()["lines"], count);
    }
    for invalid in ["", "0", "1", "left", "down twice"] {
        assert!(action_of(&json!({"kind":"scroll", "value":invalid})).is_err());
    }
}
