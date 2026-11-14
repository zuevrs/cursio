//! Tests only: a message of any wire with ONE part of it taken out or put right by something of another kind (the second pass of the audit
//! `night_wire_hostile_agent`). A valid message is the corpus; every part of it, in turn, is replaced by each of `instead()`: nothing at all,
//! every other kind of value, numbers past what fits, words that break text, a long run of two-byte letters. What a reader does with each of
//! them is the test's own to say; this only makes the messages and picks which of them are run.
//!
//! A run takes one in `STRIDE` of the variants of a message, from a place that is the message's own name, so that the messages between them
//! cover the lot and a test stays quick; `CURSIO_HOSTILE_ALL` in the environment of a run takes every one.

use serde_json::{Value, json};

/// One step on the way to a part of a message: a key of an object, or a place in a list.
#[derive(Clone, Debug)]
pub enum Step {
    Key(String),
    At(usize),
}

/// The way to every part of `value` below its top, one list for each part. At the top of a message `jsonrpc`, `id`, `method` and `type` are
/// what routes it and are left as they are; of a list the first three are walked, the rest are alike.
pub fn parts(value: &Value, top: bool, way: &mut Vec<Step>, into: &mut Vec<Vec<Step>>) {
    match value {
        Value::Object(fields) => {
            for (key, field) in fields {
                if top && matches!(key.as_str(), "jsonrpc" | "id" | "method" | "type") {
                    continue;
                }
                way.push(Step::Key(key.clone()));
                into.push(way.clone());
                parts(field, false, way, into);
                way.pop();
            }
        }
        Value::Array(items) => {
            for (at, item) in items.iter().enumerate().take(3) {
                way.push(Step::At(at));
                into.push(way.clone());
                parts(item, false, way, into);
                way.pop();
            }
        }
        _ => {}
    }
}

/// `message` with the part at `way` taken out (`instead` is none) or put right by `instead`.
pub fn confused(message: &Value, way: &[Step], instead: &Option<Value>) -> Value {
    let mut out = message.clone();
    let mut here = &mut out;
    for (n, step) in way.iter().enumerate() {
        let last = n + 1 == way.len();
        match step {
            Step::Key(key) if last => {
                match instead {
                    Some(value) => here[key.as_str()] = value.clone(),
                    None => {
                        if let Some(fields) = here.as_object_mut() {
                            fields.remove(key);
                        }
                    }
                }
                return out;
            }
            Step::Key(key) => here = &mut here[key.as_str()],
            Step::At(at) if last => {
                match instead {
                    Some(value) => here[*at] = value.clone(),
                    None => {
                        if let Some(items) = here.as_array_mut() {
                            items.remove(*at);
                        }
                    }
                }
                return out;
            }
            Step::At(at) => here = &mut here[*at],
        }
    }
    out
}

/// What a stranger puts where a part should be: nothing, every other kind of value, the numbers that do not fit, and words of the kinds that
/// break text (a control, a right-to-left mark, a long run of two-byte letters).
pub fn instead() -> Vec<Option<Value>> {
    vec![
        None,
        Some(Value::Null),
        Some(json!(true)),
        Some(json!(0)),
        Some(json!(-1)),
        Some(json!(7)),
        Some(json!(2.5)),
        Some(json!(u64::MAX)),
        Some(json!(i64::MIN)),
        Some(json!(1e300)),
        Some(json!("")),
        Some(json!("x")),
        Some(json!("\u{1b}[31m\0 \u{202e}tab\t\r\n")),
        Some(json!("\u{e9}".repeat(40_000))),
        Some(json!([])),
        Some(json!([null, 1, "a"])),
        Some(json!({})),
        Some(json!({"a": [1, {"b": null}]})),
    ]
}

/// Every message that is the same as `message` but for one part (`at_most` parts, as evenly as they stand), with the words of which part and
/// which confusion; and the message as it is, first.
pub fn confusions(label: &str, message: &Value, at_most: usize) -> Vec<(String, Value)> {
    let mut ways = Vec::new();
    parts(message, true, &mut Vec::new(), &mut ways);
    let step = ways.len().div_ceil(at_most).max(1);
    let mut all = vec![(format!("{label}: as it is"), message.clone())];
    for way in ways.iter().step_by(step) {
        for (n, wrong) in instead().iter().enumerate() {
            all.push((format!("{label}: {way:?} -> confusion {n}"), confused(message, way, wrong)));
        }
    }
    all
}

/// How many variants of a message are run: one in this many.
const STRIDE: usize = 4;

/// Whether the variant `n` of the message `label` is run.
pub fn picked(label: &str, n: usize) -> bool {
    if std::env::var_os("CURSIO_HOSTILE_ALL").is_some() {
        return true;
    }
    let start = label.bytes().fold(0usize, |sum, byte| sum.wrapping_mul(31).wrapping_add(usize::from(byte)));
    (n + start).is_multiple_of(STRIDE)
}

/// What the panic of a variant said.
pub fn panic_words(panic: &(dyn std::any::Any + Send)) -> String {
    panic.downcast_ref::<String>().cloned().or_else(|| panic.downcast_ref::<&str>().map(|text| text.to_string())).unwrap_or_else(|| "(no words)".to_string())
}

/// What goes wrong with the variants that are run, as the words of the first few that did: a variant fails by the words that `run` gives it
/// or by a panic, or by taking longer than a message is worth.
pub fn judged(variants: &[(String, Value)], run: impl Fn(&Value) -> Result<(), String>) -> Result<(), String> {
    use std::panic::{AssertUnwindSafe, catch_unwind};
    let label = variants.first().map(|(name, _)| name.as_str()).unwrap_or_default();
    let mut bad = Vec::new();
    for (n, (name, variant)) in variants.iter().enumerate() {
        if n > 0 && !picked(label, n) {
            continue;
        }
        match catch_unwind(AssertUnwindSafe(|| crate::testkit::mutate::within(name, 1, || run(variant)))) {
            Ok(Ok(())) => {}
            Ok(Err(why)) => bad.push(format!("{name}: {why}")),
            Err(panic) => bad.push(format!("{name}: PANIC {}", panic_words(&*panic))),
        }
        if bad.len() >= 4 {
            break;
        }
    }
    if bad.is_empty() { Ok(()) } else { Err(bad.join("; ")) }
}
