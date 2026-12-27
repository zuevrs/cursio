//! What an adapter has been asked and what it did about it: how many requests, how many were refused and why, how many frames and pictures were given, how long the
//! core took to answer, and which capabilities an agent lacked when it asked for something that needs them. Counts are for a person or a report to read: nothing
//! is decided by them.

use super::request::clean;
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use std::time::Duration;

/// The most different reasons that are counted by name; a reason past them is counted as `other`, so that a core cannot grow what is kept.
const MOST_REASONS: usize = 32;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Counts {
    /// Every request that was made, read or not.
    pub requests: u64,
    /// Successful dispatches and the subset with a usable comparison. Neither counts completed goals.
    pub sent: u64,
    pub observed: u64,
    /// The requests whose answer was not `ok`.
    pub refused: u64,
    /// The requests by what they asked (`preview`, `act` ..., and `unread` where the request could not be read).
    pub by_op: BTreeMap<&'static str, u64>,
    /// The refusals by their code.
    pub why: BTreeMap<String, u64>,
    /// The trees that were given.
    pub frames: u64,
    /// The pictures that were given.
    pub pictures: u64,
    /// What an agent lacked, by the word for it (`images`, `steering`, `tool_door`).
    pub missing: BTreeMap<&'static str, u64>,
    /// The requests that were timed, the time of all of them and of the longest, in microseconds.
    pub timed: u64,
    pub micros_total: u64,
    pub micros_most: u64,
}

impl Counts {
    /// One request and its answer: what it asked, whether it was refused and by what code, and the time from the request to the answer.
    pub(super) fn seen(&mut self, op: &'static str, answer: &Value, took: Duration) {
        self.requests += 1;
        *self.by_op.entry(op).or_default() += 1;
        let accepted = answer.get("ok").and_then(Value::as_bool) == Some(true);
        if op == "act" && (accepted || answer.pointer("/evidence/sent") == Some(&Value::Bool(true))) {
            self.sent += 1;
            if accepted && answer.pointer("/evidence/next").and_then(Value::as_str) == Some("check_goal") {
                self.observed += 1;
            }
        }
        if !accepted {
            self.refused += 1;
            let code = answer.pointer("/evidence/code").and_then(Value::as_str).map_or_else(|| "core".to_string(), |code| clean(code, 40));
            let named = code == "core" || self.why.contains_key(&code) || self.why.len() < MOST_REASONS;
            let code = if named { code } else { "other".to_string() };
            *self.why.entry(code).or_default() += 1;
        }
        let micros = u64::try_from(took.as_micros()).unwrap_or(u64::MAX);
        self.timed += 1;
        self.micros_total = self.micros_total.saturating_add(micros);
        self.micros_most = self.micros_most.max(micros);
    }

    /// An agent lacked something that a request needed (or that its Thread was bound without).
    pub(super) fn lacked(&mut self, what: &'static str) {
        *self.missing.entry(what).or_default() += 1;
    }

    /// The mean time of a request, in microseconds, and none where nothing was timed.
    pub(crate) fn mean_micros(&self) -> Option<u64> {
        self.micros_total.checked_div(self.timed)
    }

    pub(crate) fn to_json(&self) -> Value {
        let words = |map: &BTreeMap<&'static str, u64>| Value::Object(map.iter().map(|(key, count)| ((*key).to_string(), Value::from(*count))).collect::<Map<_, _>>());
        json!({
            "requests": self.requests,
            "sent": self.sent,
            "observed": self.observed,
            "refused": self.refused,
            "by_op": words(&self.by_op),
            "why": Value::Object(self.why.iter().map(|(key, count)| (key.clone(), Value::from(*count))).collect::<Map<_, _>>()),
            "frames": self.frames,
            "pictures": self.pictures,
            "missing": words(&self.missing),
            "latency": { "timed": self.timed, "mean_micros": self.mean_micros(), "most_micros": self.micros_most },
        })
    }
}
