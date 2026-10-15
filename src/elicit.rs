//! What an agent asks of the user with `elicitation/create`, a part of the Agent
//! Client Protocol that is not settled yet: a form of a few fields, which is
//! put to the user one field after the other (a choice, some choices, a yes or
//! no, a line of text, a number), and what was filled in is sent back as one
//! answer. omp asks all of what it asks the user (a question with answers to
//! choose from, a confirmation, a line to type) this way.
//!
//! This is the form read from what the agent sent, and the answer made of
//! what was filled in. What is shown, and how the user answers, is the
//! engine's (`acp`).

use serde_json::{Map, Value, json};

/// What one field of a form asks for.
#[derive(Debug, Clone, PartialEq)]
pub enum Kind {
    /// One of these: the value that is sent, and the words that it is shown by.
    /// `default` is the one that the agent recommends.
    One { options: Vec<(String, String)>, default: Option<usize> },
    /// Any of these.
    Many { options: Vec<(String, String)> },
    /// A yes or a no.
    Yes,
    /// A line of text.
    Text { default: Option<String> },
    /// A number; a whole one when `whole`.
    Number { whole: bool },
}

/// One field of a form.
#[derive(Debug, Clone, PartialEq)]
pub struct Field {
    /// What it is called in what is sent back.
    pub key: String,
    /// What it asks.
    pub title: String,
    /// More words about it: a heading, or what the line is for.
    pub note: Option<String>,
    /// The words that go with each of the options, in step with them (empty where there are none).
    pub notes: Vec<String>,
    pub kind: Kind,
    /// Beside a choice, a line of text that stands for the answer that is none of them
    /// ("Other (type your own)"): what it is called in what is sent back, and the words it is shown by.
    pub other: Option<(String, String)>,
}

/// A form: what it says, and what it asks.
#[derive(Debug, Clone, PartialEq)]
pub struct Form {
    pub message: String,
    pub fields: Vec<Field>,
}

/// How the words that go with an option are made: `label`, and `description` after it when there is one.
pub fn worded(label: &str, description: &str) -> String {
    if description.is_empty() { label.to_string() } else { format!("{label} \u{2014} {description}") }
}

fn text<'a>(value: &'a Value, key: &str) -> Option<&'a str> {
    value.get(key).and_then(Value::as_str).filter(|text| !text.is_empty())
}

/// Orders names the way a person would: `q2` before `q10`.
fn natural(a: &str, b: &str) -> std::cmp::Ordering {
    fn chunks(text: &str) -> Vec<(bool, String)> {
        let mut out: Vec<(bool, String)> = Vec::new();
        for ch in text.chars() {
            let digit = ch.is_ascii_digit();
            match out.last_mut() {
                Some((was, run)) if *was == digit => run.push(ch),
                _ => out.push((digit, ch.to_string())),
            }
        }
        out
    }
    let (left, right) = (chunks(a), chunks(b));
    for (x, y) in left.iter().zip(right.iter()) {
        let order = if x.0 && y.0 {
            let (nx, ny) = (x.1.trim_start_matches('0'), y.1.trim_start_matches('0'));
            nx.len().cmp(&ny.len()).then_with(|| nx.cmp(ny))
        } else {
            x.1.cmp(&y.1)
        };
        if order != std::cmp::Ordering::Equal {
            return order;
        }
    }
    left.len().cmp(&right.len())
}

/// What a choice offers: each value with the words for it, and the words that are said about each (perhaps none).
type Offers = (Vec<(String, String)>, Vec<String>);

/// The options of a choice, from `oneOf`/`anyOf` (a value and the words for it, and perhaps more
/// words about it) or from `enum` (the words are the values).
fn options_of(schema: &Value, list: &str) -> Option<Offers> {
    let entries = schema.get(list)?.as_array()?;
    let mut options = Vec::new();
    let mut notes = Vec::new();
    for entry in entries {
        match entry {
            Value::String(value) => {
                options.push((value.clone(), value.clone()));
                notes.push(String::new());
            }
            entry => {
                let value = text(entry, "const").or_else(|| text(entry, "title"))?;
                options.push((value.to_string(), text(entry, "title").unwrap_or(value).to_string()));
                notes.push(text(entry, "description").unwrap_or_default().to_string());
            }
        }
    }
    (!options.is_empty()).then_some((options, notes))
}

/// One field, read from the schema of a property.
fn field_of(key: &str, schema: &Value) -> Field {
    let title = text(schema, "title").unwrap_or(key).to_string();
    let note = text(schema, "description").map(str::to_string);
    let mut notes = Vec::new();
    let kind = match text(schema, "type") {
        Some("boolean") => Kind::Yes,
        Some("number") => Kind::Number { whole: false },
        Some("integer") => Kind::Number { whole: true },
        Some("array") => match schema.get("items").and_then(|items| options_of(items, "anyOf").or_else(|| options_of(items, "oneOf")).or_else(|| options_of(items, "enum"))) {
            Some((options, found)) => {
                notes = found;
                Kind::Many { options }
            }
            None => Kind::Text { default: None },
        },
        _ => match options_of(schema, "oneOf").or_else(|| options_of(schema, "enum")) {
            Some((options, found)) => {
                notes = found;
                let default = text(schema, "default").and_then(|wanted| options.iter().position(|(value, _)| value == wanted));
                Kind::One { options, default }
            }
            None => Kind::Text { default: text(schema, "default").map(str::to_string) },
        },
    };
    Field { key: key.to_string(), title, note, notes, kind, other: None }
}

/// The suffixes under which agents add a free-text companion property beside a choice property:
/// omp uses `<key>__other`, Claude Code uses `<key>_custom`, and Codex uses `<key>_note`.
fn other_base<'a>(key: &'a str, properties: &Map<String, Value>) -> Option<&'a str> {
    for suffix in ["__other", "_custom", "_note"] {
        if let Some(base) = key.strip_suffix(suffix)
            && let Some(parent) = properties.get(base)
            && (parent.get("oneOf").is_some()
                || parent.get("enum").is_some()
                || parent.get("items").is_some_and(|items| {
                    items.get("anyOf").is_some() || items.get("oneOf").is_some() || items.get("enum").is_some()
                }))
        {
            return Some(base);
        }
    }
    None
}

/// The form that an `elicitation/create` asks for; none when it is not one that this can show
/// (it is not a form, or there is nothing in it to ask).
pub fn form_of(params: &Value) -> Option<Form> {
    if text(params, "mode").is_some_and(|mode| mode != "form") {
        return None;
    }
    let properties = params.get("requestedSchema")?.get("properties")?.as_object()?;
    let mut keys: Vec<&String> = properties.keys().collect();
    keys.sort_by(|a, b| natural(a, b));
    let mut fields: Vec<Field> = Vec::new();
    for key in &keys {
        // `q0__other` (omp), `question_0_custom` (Claude Code), and `q0_note` (Codex) are the line of text beside the choice.
        if other_base(key, properties).is_some() {
            continue;
        }
        let mut field = field_of(key, &properties[key.as_str()]);
        for suffix in ["__other", "_custom", "_note"] {
            let beside = format!("{key}{suffix}");
            if let Some(other) = properties.get(&beside)
                && matches!(field.kind, Kind::One { .. } | Kind::Many { .. })
            {
                if suffix == "_note"
                    && let Kind::One { options, default } = &mut field.kind
                    && options.last().is_some_and(|(val, _)| val == "Other")
                {
                    options.pop();
                    field.notes.pop();
                    if *default == Some(options.len()) {
                        *default = None;
                    }
                }
                let label = if suffix == "_note" {
                    "Other"
                } else {
                    text(other, "title").unwrap_or("Other")
                };
                field.other = Some((beside, label.to_string()));
                break;
            }
        }
        fields.push(field);
    }
    if fields.is_empty() {
        return None;
    }
    let message = text(params, "message").unwrap_or_default().to_string();
    Some(Form { message, fields })
}

/// What a form says it is asking, as a title: the message when there is one, or what its field is called.
pub fn title_of(form: &Form) -> String {
    if !form.message.trim().is_empty() {
        form.message.trim().to_string()
    } else {
        form.fields[0].title.clone()
    }
}

/// The question that is put for a field: what the field asks.
pub fn asking(form: &Form, at: usize) -> String {
    let field = &form.fields[at];
    if form.fields.len() == 1 && !form.message.trim().is_empty() && field.title == field.key {
        // A form of one field that has no words of its own for it is asked by what the form says.
        form.message.trim().to_string()
    } else {
        field.title.clone()
    }
}

/// The answer that sends what was filled in.
pub fn accepted(content: Map<String, Value>) -> Value {
    json!({"action": "accept", "content": content})
}

/// The answer of a user who did not fill it in.
pub fn cancelled() -> Value {
    json!({"action": "cancel"})
}

/// The answer of a client that cannot show the form.
pub fn declined() -> Value {
    json!({"action": "decline"})
}

/// A number, as the line that was written says it, if it is one of the kind that was asked.
pub fn number_of(text: &str, whole: bool) -> Option<Value> {
    let text = text.trim();
    if whole {
        text.parse::<i64>().ok().map(Value::from)
    } else {
        text.parse::<f64>().ok().filter(|number| number.is_finite()).and_then(serde_json::Number::from_f64).map(Value::Number)
    }
}

/// What the agent asked for an answer to `yes` or `no`: the words.
pub const YES: &str = "Yes";
pub const NO: &str = "No";

#[cfg(test)]
mod tests {
    use super::*;

    /// What omp sends for a question with answers to choose from, and one that may have more than one answer.
    fn ask_dialog() -> Value {
        json!({
            "mode": "form",
            "sessionId": "s1",
            "message": "Answer 2 questions",
            "requestedSchema": {
                "type": "object",
                "properties": {
                    "q0": {
                        "type": "string",
                        "title": "What to work on?",
                        "description": "mp-skills",
                        "oneOf": [
                            {"const": "Clean", "title": "Clean", "description": "Check what is in progress"},
                            {"const": "Review", "title": "Review"}
                        ],
                        "default": "Review"
                    },
                    "q0__other": {"type": "string", "title": "Other (type your own)"},
                    "q1": {
                        "type": "array",
                        "title": "Which parts?",
                        "items": {"anyOf": [{"const": "docs", "title": "Docs"}, {"const": "tests", "title": "Tests"}]}
                    },
                    "q1__other": {"type": "string", "title": "Other (type your own)"},
                    "q10": {"type": "boolean", "title": "Sure?"},
                    "q2": {"type": "integer", "title": "How many?"}
                }
            }
        })
    }

    #[test]
    fn a_form_is_read_from_what_omp_sends_for_its_questions() {
        let form = form_of(&ask_dialog()).expect("a form");
        let keys: Vec<&str> = form.fields.iter().map(|field| field.key.as_str()).collect();
        // In the order of the questions, and q10 after q2; the lines beside are not fields of their own.
        assert_eq!(keys, ["q0", "q1", "q2", "q10"]);
        let first = &form.fields[0];
        assert_eq!(first.title, "What to work on?");
        assert_eq!(first.note.as_deref(), Some("mp-skills"));
        assert_eq!(first.other, Some(("q0__other".to_string(), "Other (type your own)".to_string())));
        assert_eq!(first.notes, ["Check what is in progress", ""]);
        match &first.kind {
            Kind::One { options, default } => {
                assert_eq!(options[0], ("Clean".to_string(), "Clean".to_string()));
                assert_eq!(*default, Some(1));
            }
            other => panic!("not a choice: {other:?}"),
        }
        assert!(matches!(&form.fields[1].kind, Kind::Many { options } if options.len() == 2));
        assert!(form.fields[1].other.is_some());
        assert_eq!(form.fields[2].kind, Kind::Number { whole: true });
        assert_eq!(form.fields[3].kind, Kind::Yes);
        assert_eq!(title_of(&form), "Answer 2 questions");
        assert_eq!(asking(&form, 1), "Which parts?");
    }

    #[test]
    fn what_omp_sends_for_a_select_a_confirmation_and_a_line_is_a_form_of_one_field() {
        let select = form_of(&json!({"mode": "form", "message": "Pick one", "requestedSchema": {"type": "object", "properties": {"value": {"type": "string", "enum": ["a", "b"]}}, "required": ["value"]}})).unwrap();
        assert!(matches!(&select.fields[0].kind, Kind::One { options, default: None } if options[1] == ("b".to_string(), "b".to_string())));
        // The field has no words of its own, so what is asked is what the form says.
        assert_eq!(asking(&select, 0), "Pick one");

        let confirm = form_of(&json!({"mode": "form", "message": "Delete it?", "requestedSchema": {"properties": {"value": {"type": "boolean"}}}})).unwrap();
        assert_eq!(confirm.fields[0].kind, Kind::Yes);

        let line = form_of(&json!({"mode": "form", "message": "Name?", "requestedSchema": {"properties": {"value": {"type": "string", "description": "a name", "default": "x"}}}})).unwrap();
        assert_eq!(line.fields[0].kind, Kind::Text { default: Some("x".to_string()) });
        assert_eq!(line.fields[0].note.as_deref(), Some("a name"));
    }

    #[test]
    fn what_is_no_form_is_none() {
        assert!(form_of(&json!({"mode": "url", "message": "Sign in", "url": "https://x"})).is_none());
        assert!(form_of(&json!({"mode": "form", "message": "x", "requestedSchema": {"properties": {}}})).is_none());
        assert!(form_of(&json!({"mode": "form", "message": "x"})).is_none());
    }

    #[test]
    fn names_are_ordered_as_a_person_orders_them() {
        let mut names = vec!["q10", "q2", "q1", "q1__other", "a", "q02"];
        names.sort_by(|a, b| natural(a, b));
        assert_eq!(names, ["a", "q1", "q1__other", "q2", "q02", "q10"]);
    }

    #[test]
    fn numbers_are_what_was_asked_for_or_none() {
        assert_eq!(number_of(" 12 ", true), Some(json!(12)));
        assert_eq!(number_of("1.5", true), None);
        assert_eq!(number_of("1.5", false), Some(json!(1.5)));
        assert_eq!(number_of("abc", false), None);
        assert_eq!(number_of("NaN", false), None);
    }

    #[test]
    fn claude_code_custom_and_codex_note_companion_fields_pair_as_other_on_the_choice() {
        let claude = form_of(&json!({
            "mode": "form",
            "message": "Which database?",
            "requestedSchema": {
                "type": "object",
                "properties": {
                    "question_0": {
                        "type": "string",
                        "title": "Which database?",
                        "description": "Storage",
                        "oneOf": [
                            {"const": "SQLite", "title": "SQLite", "description": "Embedded"},
                            {"const": "Postgres", "title": "Postgres", "description": "Server"}
                        ]
                    },
                    "question_0_custom": {
                        "type": "string",
                        "title": "Other",
                        "description": "Provide a custom answer (leave empty to use your selection above)"
                    }
                },
                "required": ["question_0"]
            }
        }))
        .expect("claude form");
        assert_eq!(claude.fields.len(), 1);
        assert_eq!(claude.fields[0].key, "question_0");
        assert_eq!(claude.fields[0].other, Some(("question_0_custom".to_string(), "Other".to_string())));

        let codex = form_of(&json!({
            "mode": "form",
            "message": "Codex needs your input to continue.",
            "requestedSchema": {
                "type": "object",
                "properties": {
                    "q_env": {
                        "type": "string",
                        "title": "Which environment?",
                        "description": "Deploy",
                        "oneOf": [
                            {"const": "Staging", "title": "Staging", "description": "Pre-prod"},
                            {"const": "Prod", "title": "Prod", "description": "Live"},
                            {"const": "Other", "title": "Other", "description": "Provide a different answer in the note field."}
                        ]
                    },
                    "q_env_note": {
                        "type": "string",
                        "title": "Additional answer or note",
                        "_meta": {"codex": {"questionId": "q_env", "role": "user_note"}}
                    }
                },
                "required": ["q_env"]
            }
        }))
        .expect("codex form");
        assert_eq!(codex.fields.len(), 1);
        assert_eq!(codex.fields[0].key, "q_env");
        assert_eq!(codex.fields[0].other, Some(("q_env_note".to_string(), "Other".to_string())));
        match &codex.fields[0].kind {
            Kind::One { options, .. } => assert_eq!(options.len(), 2, "duplicate Other option popped: {options:?}"),
            other => panic!("unexpected kind: {other:?}"),
        }
    }

    #[test]
    fn the_answers_are_what_the_protocol_says() {
        let mut content = Map::new();
        content.insert("value".to_string(), json!("a"));
        assert_eq!(accepted(content), json!({"action": "accept", "content": {"value": "a"}}));
        assert_eq!(cancelled(), json!({"action": "cancel"}));
        assert_eq!(declined(), json!({"action": "decline"}));
        assert_eq!(worded("A", "does a"), "A \u{2014} does a");
        assert_eq!(worded("A", ""), "A");
    }
}
