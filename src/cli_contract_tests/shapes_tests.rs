//! The shape files (check 3 of the audit). `shapes/NAME.json` holds the shape of the one JSON document that `cursio NAME --json` prints, found by
//! running the command over data that differ (`.par/runs/night_cli_contract/e2e/make_shapes.py` writes them from real runs of the binary).
//!
//! The grammar: an OBJECT lists every key it has, with the shape of its value; an ARRAY holds the shape of one element (`[]`: no element was
//! ever seen, so any element is let through); a SCALAR is the name of its kind, `string`, `number`, `bool` or `null`, several kinds joined with
//! `|` where the runs differed (`null|string`: the key is there and holds `null` when there is nothing to say), or `any`. The contract: the
//! KEY SET never depends on the data, so a document that has a key the shape has not, or lacks one it has, is a fault; a value of `null`
//! stands for "nothing to say" wherever a kind is named, and a shape of `null` alone means that no run ever had a value there, so it lets any
//! kind through. The files that a command with a pure builder is held to are compared in `control/shape_tests.rs`; the others are compared with
//! the real output by `e2e/cli_contract_gui.sh`.

use serde_json::{Value, json};
use std::path::PathBuf;

/// The folder of the shape files.
pub(crate) fn folder() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src/cli_contract_tests/shapes")
}

/// Every shape file: its name without `.json`, and its text, in the order of the names.
fn files() -> Vec<(String, String)> {
    let mut found: Vec<(String, String)> = std::fs::read_dir(folder())
        .expect("the folder of the shape files")
        .filter_map(|entry| entry.ok())
        .filter(|entry| entry.path().extension().is_some_and(|extension| extension == "json"))
        .map(|entry| {
            let name = entry.path().file_stem().unwrap().to_string_lossy().into_owned();
            (name, std::fs::read_to_string(entry.path()).expect("a shape file can be read"))
        })
        .collect();
    found.sort();
    found
}

const KINDS: &[&str] = &["string", "number", "bool", "null"];

/// What is wrong with a shape as a piece of the grammar.
fn grammar_faults(shape: &Value, path: &str, faults: &mut Vec<String>) {
    match shape {
        Value::String(kinds) => {
            if kinds != "any" && !kinds.split('|').all(|kind| KINDS.contains(&kind)) {
                faults.push(format!("{path}: `{kinds}` is no kind (string, number, bool, null, joined with |, or any)"));
            }
        }
        Value::Array(items) => {
            if items.len() > 1 {
                faults.push(format!("{path}: an array holds the shape of ONE element, this has {}", items.len()));
            }
            for item in items {
                grammar_faults(item, &format!("{path}[]"), faults);
            }
        }
        Value::Object(keys) => {
            for (key, sub) in keys {
                if key.ends_with('?') {
                    faults.push(format!("{path}.{key}: a key that is marked as missing from some runs: the key set depends on the data"));
                }
                grammar_faults(sub, &format!("{path}.{key}"), faults);
            }
        }
        other => faults.push(format!("{path}: a shape is a string, an array or an object, not {other}")),
    }
}

fn kind_of(value: &Value) -> &'static str {
    match value {
        Value::Null => "null",
        Value::Bool(_) => "bool",
        Value::Number(_) => "number",
        Value::String(_) => "string",
        Value::Array(_) => "an array",
        Value::Object(_) => "an object",
    }
}

fn conform(shape: &Value, value: &Value, path: &str, faults: &mut Vec<String>) {
    match shape {
        Value::String(kinds) => {
            let kind = kind_of(value);
            let named: Vec<&str> = kinds.split('|').collect();
            // `any`, a `null` (nothing to say) and a shape that only ever saw `null` let the value through.
            if kinds != "any" && kind != "null" && named != ["null"] && !named.contains(&kind) {
                faults.push(format!("{path}: wants {kinds}, has {kind}"));
            }
        }
        Value::Array(items) => match value {
            Value::Array(elements) => {
                if let Some(item) = items.first() {
                    for (at, element) in elements.iter().enumerate() {
                        conform(item, element, &format!("{path}[{at}]"), faults);
                    }
                }
            }
            Value::Null => {}
            other => faults.push(format!("{path}: wants an array, has {}", kind_of(other))),
        },
        Value::Object(keys) => match value {
            Value::Object(has) => {
                for key in keys.keys().filter(|key| !has.contains_key(*key)) {
                    faults.push(format!("{path}.{key}: the key is missing (it holds null when there is nothing to say)"));
                }
                for key in has.keys().filter(|key| !keys.contains_key(*key)) {
                    faults.push(format!("{path}.{key}: a key that the shape does not have"));
                }
                for (key, sub) in keys {
                    if let Some(inner) = has.get(key) {
                        conform(sub, inner, &format!("{path}.{key}"), faults);
                    }
                }
            }
            Value::Null => {}
            other => faults.push(format!("{path}: wants an object, has {}", kind_of(other))),
        },
        _ => faults.push(format!("{path}: unreadable shape")),
    }
}

/// What is wrong with `value` as a document of `shape`: empty when it keeps it.
pub(crate) fn conforms(shape: &Value, value: &Value) -> Vec<String> {
    let mut faults = Vec::new();
    // A document is an object or an array, never `null` itself.
    if value.is_null() {
        return vec!["$: a document, not null".to_string()];
    }
    conform(shape, value, "$", &mut faults);
    faults
}

#[test]
fn every_shape_file_is_a_document_of_the_grammar_and_holds_no_key_that_depends_on_the_data() {
    let files = files();
    assert!(files.len() >= 40, "only {} shape files: the folder `src/cli_contract_tests/shapes/` moved or was emptied", files.len());
    let mut faults = Vec::new();
    for (name, text) in &files {
        match serde_json::from_str::<Value>(text) {
            Ok(shape) => {
                if !(shape.is_object() || shape.is_array()) {
                    faults.push(format!("{name}: the shape of a document is an object or an array"));
                }
                grammar_faults(&shape, name, &mut faults);
            }
            Err(error) => faults.push(format!("{name}: not JSON: {error}")),
        }
        assert!(name.chars().all(|letter| letter.is_ascii_lowercase() || letter.is_ascii_digit() || letter == '-'), "{name}: a file is named by the words of the command, joined with -");
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

#[test]
fn a_document_keeps_its_shape_only_with_the_same_key_set_whatever_the_data() {
    let shape = json!({ "pane": "number", "name": "null|string", "tags": ["string"], "caps": { "deep": "bool" }, "open": [] });
    let whole = json!({ "pane": 3, "name": "a", "tags": ["x", "y"], "caps": { "deep": true }, "open": [1, "two", {}] });
    assert_eq!(conforms(&shape, &whole), Vec::<String>::new());
    // Nothing to say is `null`, not a missing key; an empty list is a list.
    let nothing = json!({ "pane": 3, "name": null, "tags": [], "caps": { "deep": false }, "open": [] });
    assert_eq!(conforms(&shape, &nothing), Vec::<String>::new());
    // A key that is left out when there is nothing to say is the fault, and so is a key that came from nowhere.
    let left_out = json!({ "pane": 3, "tags": [], "caps": { "deep": false }, "open": [] });
    assert_eq!(conforms(&shape, &left_out), vec!["$.name: the key is missing (it holds null when there is nothing to say)"]);
    let gained = json!({ "pane": 3, "name": null, "tags": [], "caps": { "deep": false, "more": 1 }, "open": [], "extra": 1 });
    let mut said = conforms(&shape, &gained);
    said.sort();
    assert_eq!(said, vec!["$.caps.more: a key that the shape does not have", "$.extra: a key that the shape does not have"]);
    // A kind that is not the shape's is a fault, in an element of a list too.
    assert_eq!(conforms(&shape, &json!({ "pane": "3", "name": null, "tags": [1], "caps": { "deep": 1 }, "open": [] })).len(), 3);
    // A shape of `null` alone never saw a value, and `any` takes all.
    let unseen = json!({ "task": "null", "free": "any" });
    assert_eq!(conforms(&unseen, &json!({ "task": "write it", "free": [1] })), Vec::<String>::new());
    assert_eq!(conforms(&json!([]), &json!(null)), vec!["$: a document, not null"]);
}

#[test]
fn the_grammar_refuses_what_the_tool_never_writes() {
    let mut faults = Vec::new();
    grammar_faults(&json!({ "a?": "string", "b": "text", "c": ["string", "number"], "d": 5 }), "x", &mut faults);
    faults.sort();
    assert_eq!(faults.len(), 4, "{faults:#?}");
}

/// The file names that `cursio --help` promises a document for in the control family: a line of its usage that names a command and `--json`.
fn control_commands_that_say_json() -> Vec<String> {
    let mut named = Vec::new();
    for line in crate::control::USAGE.lines() {
        let Some(command) = line.strip_prefix("       cursio ") else { continue };
        if !command.contains("--json") {
            continue;
        }
        let words: Vec<&str> = command.split_whitespace().take_while(|word| word.chars().all(|letter| letter.is_ascii_lowercase())).collect();
        if words.first().is_some_and(|verb| crate::control::run_known(verb)) {
            named.push(words.join("-"));
        }
    }
    named.sort();
    named.dedup();
    named
}

#[test]
fn every_command_of_the_control_family_that_says_json_has_a_shape_file_and_each_such_file_is_said_by_a_usage_line() {
    let said = control_commands_that_say_json();
    assert!(said.len() >= 10, "{said:?}: the usage lines were not read");
    let files: Vec<String> = files().into_iter().map(|(name, _)| name).collect();
    for name in &said {
        assert!(files.contains(name), "cursio {name} says --json in its usage and has no shape file `shapes/{name}.json`");
    }
    let family = ["ps", "whoami", "spawn", "wait", "restart", "tab-", "agent-"];
    for file in files.iter().filter(|file| family.iter().any(|start| file.starts_with(start))) {
        assert!(said.contains(file), "`shapes/{file}.json` is a command that the usage does not say --json for");
    }
}
