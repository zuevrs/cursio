//! The boundary as JSON: what a request may say, and the one shape of every answer.
//!
//! A request is read strictly. A key that the operation does not take is a refusal, so a claim that was never part of the boundary (`approved`, `consent`, `admin`) is
//! not read and not ignored: it ends the request. The `selector` and the `action` are the agent's words; the `thread`, the `lease`, the `window`, the `generation`, the
//! `frame` and the `scope` are put in by the host that holds the lease, and are only ever compared with what this adapter itself made or was told by that host, never
//! believed for their own sake.
//!
//! `stop` and `pause` are the exception, and the other way round: they are read loosely, because a request that ends the work must end it even when it is malformed.
//! One that does not name a lease ends them all.

use super::backend::{Do, Expansion};
use crate::screen::one_line;
use crate::screen::tree::{MOST_ELEMENT_TEXT, MOST_TREE_ELEMENTS};
use serde_json::{Map, Value};

/// The version of the boundary that this adapter speaks.
const VERSION: i64 = 1;

/// The longest opaque string of a request, in bytes.
const LONGEST: usize = 200;

/// The most characters that `set_value` puts into an element in one go.
pub(super) const MOST_SET: usize = 2000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Op {
    Preview,
    Show,
    Act,
    Resume,
    Replay,
}

impl Op {
    fn word(self) -> &'static str {
        match self {
            Op::Preview => "preview",
            Op::Show => "show",
            Op::Act => "act",
            Op::Resume => "resume",
            Op::Replay => "replay",
        }
    }
}

/// What the person approved to be seen: one window, or one whole display. Input is never part of it: a lease that was made for a display can look and nothing else.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Scope {
    Window,
    Display,
}

impl Scope {
    pub(super) fn word(self) -> &'static str {
        match self {
            Scope::Window => "window",
            Scope::Display => "display",
        }
    }
}

/// Whose request it is, as the host says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Who {
    pub thread: String,
    pub lease: String,
}

/// What the request is about.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Target {
    pub window: String,
    pub scope: Scope,
}

/// Which element is meant: by the number it had in the last tree, or by what it says of itself.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Selector {
    Ref(usize),
    Match { id: Option<String>, name: Option<String>, role: Option<String> },
}

/// What is to be done to it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Action {
    Invoke,
    Toggle,
    Expand,
    Collapse,
    Select,
    Focus,
    Scroll(i32),
    SetValue(String),
    Key(String),
}

impl Action {
    pub(super) fn transition(state: Option<Expansion>) -> Option<Self> {
        match state?.next()? {
            Do::Expand => Some(Self::Expand),
            Do::Collapse => Some(Self::Collapse),
            _ => None,
        }
    }

    pub(super) fn word(&self) -> &'static str {
        match self {
            Action::Invoke => "invoke",
            Action::Toggle => "toggle",
            Action::Expand => "expand",
            Action::Collapse => "collapse",
            Action::Select => "select",
            Action::Focus => "focus",
            Action::Scroll(_) => "scroll",
            Action::Key(_) => "key",
            Action::SetValue(_) => "set_value",
        }
    }

    pub(super) fn to_do(&self) -> Do {
        match self {
            Action::Invoke => Do::Invoke,
            Action::Toggle => Do::Toggle,
            Action::Expand => Do::Expand,
            Action::Collapse => Do::Collapse,
            Action::Select => Do::Select,
            Action::Focus => Do::Focus,
            Action::Scroll(lines) => Do::Scroll(*lines),
            Action::Key(key) => Do::Key(key.clone()),
            Action::SetValue(text) => Do::SetValue(text.clone()),
        }
    }
}

/// What `show`, `act` and `replay` ask for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Work {
    pub who: Who,
    pub target: Target,
    pub generation: String,
    pub frame: String,
    pub selector: Selector,
    pub action: Action,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Request {
    Preview { who: Who, target: Target, generation: Option<String> },
    Resume { who: Who, target: Target, generation: String },
    Show(Work),
    Act(Work),
    Replay(Work),
}

/// Why a request was not done. `code` is the stable word a program branches on; `reason` is a sentence for a person.
#[derive(Debug)]
pub(super) struct Refusal {
    pub code: &'static str,
    pub reason: String,
    pub evidence: Option<Box<Value>>,
}

impl Refusal {
    pub(super) fn new(code: &'static str, reason: impl Into<String>) -> Self {
        Refusal { code, reason: reason.into(), evidence: None }
    }

    pub(super) fn with(mut self, evidence: Value) -> Self {
        self.evidence = Some(Box::new(evidence));
        self
    }
}

fn bad(reason: impl Into<String>) -> Refusal {
    Refusal::new("bad_request", reason)
}

/// What was done, for the answer.
#[derive(Debug)]
pub(super) struct Done {
    pub reason: String,
    pub tree: Option<Value>,
    pub evidence: Option<Value>,
}

impl Done {
    pub(super) fn new(reason: impl Into<String>) -> Self {
        Done { reason: reason.into(), tree: None, evidence: None }
    }

    pub(super) fn tree(mut self, tree: Value) -> Self {
        self.tree = Some(tree);
        self
    }

    pub(super) fn evidence(mut self, evidence: Value) -> Self {
        self.evidence = Some(evidence);
        self
    }
}

/// The one shape of an answer: `ok`, `reason`, and a `tree` or `evidence` when there is one. A refusal always carries its `code` in the evidence.
pub(super) fn answer(result: Result<Done, Refusal>) -> Value {
    let mut out = Map::new();
    match result {
        Ok(done) => {
            out.insert("ok".into(), Value::Bool(true));
            out.insert("reason".into(), Value::String(done.reason));
            if let Some(tree) = done.tree {
                out.insert("tree".into(), tree);
            }
            if let Some(evidence) = done.evidence {
                out.insert("evidence".into(), evidence);
            }
        }
        Err(refusal) => {
            out.insert("ok".into(), Value::Bool(false));
            out.insert("reason".into(), Value::String(refusal.reason));
            let mut evidence = Map::new();
            evidence.insert("code".into(), Value::String(refusal.code.to_string()));
            if let Some(more) = refusal.evidence.map(|boxed| *boxed)
                && let Value::Object(more) = more
            {
                evidence.extend(more);
            }
            out.insert("evidence".into(), Value::Object(evidence));
        }
    }
    Value::Object(out)
}

/// Text from outside, made safe to say: no control character, and none of the marks that make text run backwards or vanish; a line break or a tab is a space. Window
/// titles and element names are the target's own words, and may be written to mislead whoever reads them.
pub(super) fn tidy(text: &str) -> String {
    let invisible = |c: char| {
        matches!(c, '\u{200B}'..='\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2060}'..='\u{2064}' | '\u{2066}'..='\u{206F}' | '\u{FEFF}')
    };
    text.chars()
        .filter_map(|c| if c.is_whitespace() { Some(' ') } else if c.is_control() || invisible(c) { None } else { Some(c) })
        .collect()
}

/// A word of a request, as it is told back: short, on one line, safe.
fn shown(text: &str) -> String {
    one_line(&tidy(text), 40)
}

/// An opaque string of the host: plain, and not long.
fn string(object: &Map<String, Value>, key: &'static str) -> Result<String, Refusal> {
    let Some(value) = object.get(key) else { return Err(bad(format!("the key `{key}` is missing"))) };
    let Some(text) = value.as_str() else { return Err(bad(format!("the key `{key}` is not a string"))) };
    if text.is_empty() || text.len() > LONGEST || text.chars().any(char::is_control) {
        return Err(bad(format!("the key `{key}` is not a plain string of 1 to {LONGEST} bytes")));
    }
    Ok(text.to_string())
}

fn scope(object: &Map<String, Value>) -> Result<Scope, Refusal> {
    match object.get("scope") {
        None => Err(bad("the key `scope` is missing")),
        Some(Value::String(word)) if word == "window" => Ok(Scope::Window),
        Some(Value::String(word)) if word == "display" => Ok(Scope::Display),
        Some(_) => Err(Refusal::new("bad_scope", "`scope` is `window` or `display`")),
    }
}

fn selector(value: &Value) -> Result<Selector, Refusal> {
    let bad_selector = |why: String| Refusal::new("bad_selector", why);
    let Some(object) = value.as_object() else { return Err(bad_selector("`selector` is an object".into())) };
    if let Some(key) = object.keys().find(|key| !matches!(key.as_str(), "ref" | "id" | "name" | "role")) {
        return Err(bad_selector(format!("a selector has no key `{}`", shown(key))));
    }
    if let Some(number) = object.get("ref") {
        if object.len() != 1 {
            return Err(bad_selector("`ref` stands alone in a selector".into()));
        }
        let index = number.as_u64().and_then(|n| usize::try_from(n).ok()).filter(|n| (1..=MOST_TREE_ELEMENTS).contains(n));
        return match index {
            Some(index) => Ok(Selector::Ref(index)),
            None => Err(bad_selector(format!("`ref` is a number from 1 to {MOST_TREE_ELEMENTS}"))),
        };
    }
    let text = |key: &str| -> Result<Option<String>, Refusal> {
        match object.get(key) {
            None => Ok(None),
            Some(Value::String(text)) if !text.trim().is_empty() && text.chars().count() <= MOST_ELEMENT_TEXT => Ok(Some(text.clone())),
            Some(_) => Err(bad_selector(format!("`{key}` of a selector is a text of 1 to {MOST_ELEMENT_TEXT} letters"))),
        }
    };
    let (id, name, role) = (text("id")?, text("name")?, text("role")?);
    if id.is_none() && name.is_none() {
        return Err(bad_selector("a selector names a `ref`, an `id` or a `name`".into()));
    }
    Ok(Selector::Match { id, name, role })
}

fn action(value: &Value) -> Result<Action, Refusal> {
    let bad_action = |why: String| Refusal::new("bad_action", why);
    let Some(object) = value.as_object() else { return Err(bad_action("`action` is an object".into())) };
    let Some(kind) = object.get("kind").and_then(Value::as_str) else { return Err(bad_action("`action` has a `kind`".into())) };
    let allowed: &[&str] = match kind {
        "scroll" => &["kind", "lines"],
        "key" => &["kind", "key"],
        "set_value" => &["kind", "text"],
        _ => &["kind"],
    };
    if let Some(key) = object.keys().find(|key| !allowed.contains(&key.as_str())) {
        return Err(bad_action(format!("an action of kind `{}` has no key `{}`", shown(kind), shown(key))));
    }
    Ok(match kind {
        "invoke" => Action::Invoke,
        "toggle" => Action::Toggle,
        "expand" => Action::Expand,
        "collapse" => Action::Collapse,
        "select" => Action::Select,
        "focus" => Action::Focus,
        "key" => match object.get("key").and_then(Value::as_str) {
            Some(key) if crate::screen::attended_guard::canonical_key(key) => Action::Key(key.into()),
            _ => return Err(bad_action("unsupported chord".into())),
        },
        "scroll" => match object.get("lines").and_then(Value::as_i64) {
            Some(lines @ (-1 | 1)) => Action::Scroll(lines as i32),
            _ => return Err(bad_action("one vertical UIA step requires -1 or 1".into())),
        },
        "set_value" => {
            let Some(text) = object.get("text").and_then(Value::as_str) else { return Err(bad_action("`set_value` has a `text`".into())) };
            if text.chars().count() > MOST_SET || text.chars().any(|c| c.is_control() && c != '\n' && c != '\t') {
                return Err(bad_action(format!("the `text` of `set_value` is up to {MOST_SET} letters with no control character")));
            }
            Action::SetValue(text.to_string())
        }
        other => return Err(bad_action(format!("`{}` is not an action", shown(other)))),
    })
}

/// Reads a request of the five operations that do work or look. `stop` and `pause` are read by [`revoking`] before this is asked.
pub(super) fn parse(request: &Value) -> Result<Request, Refusal> {
    let Some(object) = request.as_object() else { return Err(bad("the request is not a JSON object")) };
    match object.get("v") {
        None => return Err(bad("the key `v` is missing")),
        Some(version) if version.as_i64() == Some(VERSION) => {}
        Some(_) => return Err(Refusal::new("bad_version", "this adapter speaks version 1 of the boundary")),
    }
    let op = match object.get("op").and_then(Value::as_str) {
        Some("preview") => Op::Preview,
        Some("show") => Op::Show,
        Some("act") => Op::Act,
        Some("resume") => Op::Resume,
        Some("replay") => Op::Replay,
        Some(other) => return Err(Refusal::new("bad_op", format!("`{}` is not an operation of this adapter", shown(other)))),
        None => return Err(bad("the key `op` is missing or is not a string")),
    };
    let (required, optional): (&[&str], &[&str]) = match op {
        Op::Preview => (&["thread", "lease", "window", "scope"], &["generation"]),
        Op::Resume => (&["thread", "lease", "window", "scope", "generation"], &[]),
        Op::Show | Op::Act | Op::Replay => {
            (&["thread", "lease", "window", "scope", "generation", "frame", "selector", "action"], &[])
        }
    };
    if let Some(key) = object.keys().find(|key| !matches!(key.as_str(), "v" | "op") && ![required, optional].concat().contains(&key.as_str())) {
        return Err(bad(format!("the key `{}` is not part of a `{}` request", shown(key), op.word())));
    }
    let who = Who { thread: string(object, "thread")?, lease: string(object, "lease")? };
    let target = Target { window: string(object, "window")?, scope: scope(object)? };
    Ok(match op {
        Op::Preview => {
            let generation = if object.contains_key("generation") { Some(string(object, "generation")?) } else { None };
            Request::Preview { who, target, generation }
        }
        Op::Resume => Request::Resume { who, target, generation: string(object, "generation")? },
        Op::Show | Op::Act | Op::Replay => {
            let work = Work {
                who,
                target,
                generation: string(object, "generation")?,
                frame: string(object, "frame")?,
                selector: selector(object.get("selector").unwrap_or(&Value::Null))?,
                action: action(object.get("action").unwrap_or(&Value::Null))?,
            };
            match op {
                Op::Show => Request::Show(work),
                Op::Act => Request::Act(work),
                _ => Request::Replay(work),
            }
        }
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Ending {
    Pause,
    Stop,
}

/// A request to pause or to stop, read as loosely as it can be: the lease if it names one, and nothing else is looked at.
pub(super) struct Revoking {
    pub ending: Ending,
    pub lease: Option<String>,
}

pub(super) fn revoking(request: &Value) -> Option<Revoking> {
    let object = request.as_object()?;
    let ending = match object.get("op")?.as_str()? {
        "pause" => Ending::Pause,
        "stop" => Ending::Stop,
        _ => return None,
    };
    let lease = object
        .get("lease")
        .and_then(Value::as_str)
        .filter(|lease| !lease.is_empty() && lease.len() <= LONGEST && !lease.chars().any(char::is_control))
        .map(str::to_string);
    Some(Revoking { ending, lease })
}
