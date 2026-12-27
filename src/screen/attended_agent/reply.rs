//! The words of an answer: what an agent is told when it is refused, and how much of what the core said goes on to it.
//!
//! An answer is `{"ok": bool, "reason": text}` with a `tree` or an `evidence` where there is one. The core's evidence is passed on, but cut to a few levels and a few
//! words, with no place in it (what an agent may act on is said by what it is, and the tree of the window holds no place either).

use super::request::{PLACES, Refused, Request, clean};
use serde_json::{Map, Value};

/// The longest reason.
const MOST_REASON: usize = 300;

/// The longest text in the evidence.
const MOST_TEXT: usize = 200;

/// The most keys of an object, or items of a list, in the evidence.
const MOST_ITEMS: usize = 32;

/// How many levels of objects and lists the evidence goes down.
const MOST_DEPTH: usize = 4;

/// `{"ok": ok, "reason": reason}`, with the evidence where there is some.
pub(super) fn answer(ok: bool, reason: &str, evidence: Map<String, Value>) -> Value {
    let mut out = Map::new();
    out.insert("ok".into(), ok.into());
    out.insert("reason".into(), clean(reason, MOST_REASON).into());
    let mut evidence = evidence;
    if !ok {
        evidence.insert("next".into(), "stop".into());
    }
    if !evidence.is_empty() {
        out.insert("evidence".into(), Value::Object(evidence));
    }
    Value::Object(out)
}

/// A request that went no further: the sentence says why, and the code in the evidence is for a program.
pub(super) fn refusal(refused: &Refused) -> Value {
    let mut evidence = Map::new();
    evidence.insert("code".into(), refused.code.into());
    answer(false, &refused.reason, evidence)
}

/// A refusal that also says which capabilities of the agent were missing for what it asked.
pub(super) fn missing(refused: &Refused, lacks: &[&str]) -> Value {
    let mut evidence = Map::new();
    evidence.insert("code".into(), refused.code.into());
    evidence.insert("missing".into(), lacks.iter().map(|word| Value::from(*word)).collect::<Vec<_>>().into());
    answer(false, &refused.reason, evidence)
}

/// The text, the numbers and the nesting of a piece of evidence brought within bounds.
pub(super) fn tidy(value: &Value, depth: usize) -> Value {
    match value {
        Value::String(text) => Value::String(clean(text, MOST_TEXT)),
        Value::Array(items) if depth < MOST_DEPTH => Value::Array(items.iter().take(MOST_ITEMS).map(|item| tidy(item, depth + 1)).collect()),
        Value::Object(map) if depth < MOST_DEPTH => Value::Object(tidy_map(map, depth + 1)),
        Value::Array(_) | Value::Object(_) => Value::Null,
        other => other.clone(),
    }
}

/// The keys of an object brought within bounds, less those that say where something is.
pub(super) fn tidy_map(map: &Map<String, Value>, depth: usize) -> Map<String, Value> {
    map.iter()
        .filter_map(|(key, value)| {
            let name = clean(key, 40);
            if PLACES.contains(&name.as_str()) || matches!(name.as_str(),
                "image" | "receipt" | "result" | "next" | "step" | "effect" | "verified" | "sent" | "observed" | "dispatch_only"
                | "status" | "replacement" | "confirmed" | "success" | "completed"
            ) {
                return None;
            }
            Some((name, tidy(value, depth)))
        })
        .take(MOST_ITEMS)
        .collect()
}

/// What the core said, in the form of an answer. A word of it that is not in that form is a refusal: the agent is never told `ok` by something that did not say it.
pub(super) fn from_core(said: &Value) -> Value {
    let bad = || refusal(&Refused::new("bad_answer", "the core did not answer in the form of boundary v1"));
    let Some(map) = said.as_object() else {
        return bad();
    };
    let Some(ok) = map.get("ok").and_then(Value::as_bool) else {
        return bad();
    };
    let reason = map.get("reason").and_then(Value::as_str).unwrap_or("");
    let reason = if !ok && reason.trim().is_empty() { "refused" } else { reason };
    let evidence = match map.get("evidence") {
        // Only the adapter can publish a scoped result, progress or vetted pixels.
        Some(Value::Object(evidence)) => tidy_map(evidence, 1),
        _ => Map::new(),
    };
    answer(ok, reason, evidence)
}

pub(super) fn action(raw: &Value, request: &Request) -> Value {
    let mut out = from_core(raw);
    let Some(action) = &request.action else { return out };
    if let Some(evidence) = out.get_mut("evidence").and_then(Value::as_object_mut)
        && (raw["ok"] != true || raw.pointer("/evidence/done").is_some_and(|done| done != action.kind.word()))
    {
        evidence.remove("done");
    }
    // The controller can lose the lease after dispatch. Preserve that fact
    // without treating the refusal as an approval or a verified observation.
    if raw["ok"] == false && raw.pointer("/evidence/sent") == Some(&Value::Bool(true)) {
        out["evidence"]["sent"] = true.into();
        out["evidence"]["next"] = "stop_unverified".into();
        out["evidence"]["result"] = serde_json::json!({"status":"unverified"});
    }
    out
}

pub(super) fn interrupted(said: Value) -> Value {
    if said["ok"] != true {
        return said;
    }
    let mut evidence = Map::new();
    evidence.insert("result".into(), serde_json::json!({"status":"unverified"}));
    evidence.insert("next".into(), "stop_unverified".into());
    answer(true, "the step was sent before the Thread changed: do not repeat it", evidence)
}
