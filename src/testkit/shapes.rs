//! The check of a JSON document against the shape file of a command (the grammar is in `cli_contract_tests::shapes_tests`): the key set never depends on the data, and a
//! value of `null` stands for "nothing to say" wherever a kind is named. The tests of the engine hold what a command prints to its shape, so the check is here and
//! not in the lint of the command line.

use serde_json::Value;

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
pub fn conforms(shape: &Value, value: &Value) -> Vec<String> {
    let mut faults = Vec::new();
    // A document is an object or an array, never `null` itself.
    if value.is_null() {
        return vec!["$: a document, not null".to_string()];
    }
    conform(shape, value, "$", &mut faults);
    faults
}
