//! Answers that were made and could not be told: a call of the tool that was cut off after the window had carried it out.
//!
//! The tool's program can be stopped (the agent cancels the call, the person interrupts the agent, the program dies) while the window's process is still doing what the call
//! asked, and what it did is then answered to nobody. The window is as the step left it, but the agent that asked does not know the step was done, and the next thing it does
//! may be the same step again. So the answer to a step that was carried out and could not be written back is kept for the Thread whose call it was, and the next answer to
//! that Thread says what it was, in `evidence.earlier`: the step, and what it came to. Nothing here carries a call out again; it only tells.
//!
//! What is kept is kept for one yes of the person, the grant that the step was made under (the id of its lease, which is never made again), and it is told to that yes alone. A
//! Thread that is stopped and lent a window again, or whose agent was replaced, is given a new grant, and what the agent of the old one missed is no business of the new one's: the
//! program that is asking may be another's, and its answer must not carry what another was shown. So an answer under a grant other than the one that kept the notes finds none,
//! and lets them go.

use crate::screen::attended::Code;
use crate::unpoisoned::Locked as _;
use serde_json::{Map, Value, json};
use std::sync::Mutex;

/// The most answers kept for a Thread: the oldest goes first.
const MOST_PER_THREAD: usize = 5;

/// The most Threads that have any: a Thread that went and never called again is let go of in time.
const MOST_THREADS: usize = 16;

/// The longest word of an element in a note: what the agent said of it, cut.
const MOST_WORD: usize = 80;

/// What is said with the notes.
const NOTE: &str = "These calls of yours were carried out, and their answers never reached you (the call was cut off, or its answer came too late). \
    Do not make them again unless the app has changed since (a new build is a new window): look at the window to see where it stands.";

/// What was not told, for each Thread, oldest first: one yes of the person for each, and what its agent missed.
#[derive(Default)]
pub(super) struct Missed {
    kept: Mutex<Vec<Kept>>,
}

/// What one Thread's agent missed under one yes.
struct Kept {
    thread: String,
    /// The yes that the steps were made under: the id of its lease.
    grant: String,
    notes: Vec<Value>,
}

impl Missed {
    /// Keeps what the answer `envelope` to the call `arguments` of `thread` came to under `grant`, when the call was a step that went out. A look, a refusal and a step that was not
    /// made are not kept: nothing was done that the agent has to be told of.
    pub(super) fn keep(&self, thread: &str, grant: &str, arguments: &Value, envelope: &Value) {
        if let Some(note) = note_of(arguments, envelope) {
            self.put_back(thread, grant, vec![note]);
        }
    }

    /// Keeps `notes` for `thread` under `grant`, after what it has under that grant: the newest `MOST_PER_THREAD` stay. What the Thread had kept under another grant was of a yes that is
    /// over, and it is let go of, so that a Thread never has the notes of two yes at once.
    pub(super) fn put_back(&self, thread: &str, grant: &str, notes: Vec<Value>) {
        if notes.is_empty() {
            return;
        }
        let mut kept = self.kept.locked();
        let at = match kept.iter().position(|held| held.thread == thread) {
            Some(at) => at,
            None => {
                if kept.len() >= MOST_THREADS {
                    kept.remove(0);
                }
                kept.push(Kept { thread: thread.to_string(), grant: grant.to_string(), notes: Vec::new() });
                kept.len() - 1
            }
        };
        if kept[at].grant != grant {
            kept[at] = Kept { thread: thread.to_string(), grant: grant.to_string(), notes: Vec::new() };
        }
        let own = &mut kept[at].notes;
        own.extend(notes);
        let over = own.len().saturating_sub(MOST_PER_THREAD);
        own.drain(..over);
    }

    /// What is kept for `thread` under `grant`, for its next answer to carry: it is no longer kept. What the Thread has under another grant is not this one's to be told, and it is let
    /// go of as well, for the yes that missed it is over and its id is never made again.
    pub(super) fn take(&self, thread: &str, grant: &str) -> Vec<Value> {
        let mut kept = self.kept.locked();
        match kept.iter().position(|held| held.thread == thread) {
            Some(at) => {
                let held = kept.remove(at);
                if held.grant == grant { held.notes } else { Vec::new() }
            }
            None => Vec::new(),
        }
    }

    /// Lets go of what is kept for `thread` whatever yes it was kept under: the Thread holds no yes now, so there is none that it could be told to.
    pub(super) fn forget(&self, thread: &str) {
        self.kept.locked().retain(|held| held.thread != thread);
    }

    /// How many Threads have notes kept, for a test to see that what is over is let go of.
    #[cfg(any(test, test_support))]
    pub(super) fn held(&self) -> usize {
        self.kept.locked().len()
    }
}

/// Whether `envelope` is the answer of a window that did not serve the call at all (`not_connected`: nothing is open for the Thread, or what the window says of it changed since the Go and its
/// task is about to end). What an agent missed is not told in such an answer: the program that asks may be that of the agent that took the Thread over, and the answer is no word of the
/// window that the step was made in.
pub(super) fn unserved(envelope: &Value) -> bool {
    inner(envelope).is_some_and(|answer| answer.pointer("/evidence/code").and_then(Value::as_str) == Some(Code::NotConnected.word()))
}

/// The answer of the tool that an envelope carries (`content[0].text`, which is JSON).
fn inner(envelope: &Value) -> Option<Value> {
    serde_json::from_str(envelope.pointer("/content/0/text")?.as_str()?).ok()
}

/// A word that the agent said, cut: what it called an element comes back to it in its own words.
fn said(value: Option<&Value>) -> Option<Value> {
    let text = value?.as_str()?;
    Some(Value::from(crate::graphemes::head(text, MOST_WORD)))
}

/// What a step that went out came to, in a few words, for the agent that made it: what it asked, and what the window's side answered. None for what is no such step.
fn note_of(arguments: &Value, envelope: &Value) -> Option<Value> {
    if arguments.get("op").and_then(Value::as_str) != Some("act") {
        return None;
    }
    let answer = inner(envelope)?;
    // A step went out when the answer says it was done, or says that it was sent and that nothing was checked after it.
    let sent = answer.get("evidence").and_then(|evidence| evidence.get("sent")).and_then(Value::as_bool) == Some(true);
    if answer.get("ok").and_then(Value::as_bool) != Some(true) && !sent {
        return None;
    }
    let mut element = Map::new();
    for key in ["id", "role", "name"] {
        if let Some(word) = said(arguments.get("selector").and_then(|selector| selector.get(key))) {
            element.insert(key.to_string(), word);
        }
    }
    let mut call = Map::new();
    call.insert("op".to_string(), "act".into());
    if let Some(kind) = said(arguments.get("action").and_then(|action| action.get("kind"))) {
        call.insert("action".to_string(), kind);
    }
    call.insert("element".to_string(), Value::Object(element));
    let mut note = Map::new();
    note.insert("call".to_string(), Value::Object(call));
    note.insert("ok".to_string(), answer.get("ok").cloned().unwrap_or(Value::Bool(false)));
    if let Some(reason) = answer.get("reason") {
        note.insert("reason".to_string(), reason.clone());
    }
    for key in ["result", "code"] {
        if let Some(told) = answer.get("evidence").and_then(|evidence| evidence.get(key)) {
            note.insert(key.to_string(), told.clone());
        }
    }
    Some(Value::Object(note))
}

/// Puts `notes` into the answer that `envelope` carries, as `evidence.earlier`. False where the answer cannot take them (it is not the tool's own, or its evidence is not a map):
/// then the envelope is as it was.
pub(super) fn carry(envelope: &mut Value, notes: &[Value]) -> bool {
    let Some(mut answer) = inner(envelope) else { return false };
    {
        let Some(map) = answer.as_object_mut() else { return false };
        let Some(evidence) = map.entry("evidence").or_insert_with(|| json!({})).as_object_mut() else { return false };
        evidence.insert("earlier".to_string(), json!({ "note": NOTE, "calls": notes }));
    }
    let Some(text) = envelope.pointer_mut("/content/0/text") else { return false };
    *text = Value::String(answer.to_string());
    true
}
