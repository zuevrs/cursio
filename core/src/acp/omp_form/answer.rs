//! What omp takes as the answer of a form (`html-form-data.ts` and the response check of `rpc-mode.ts` of omp 19.1.0), done here before anything is sent: the value that
//! each kind of field gives, the rules that omp applies when a form is submitted (`required`, `min`, `max`, `minlength`, `maxlength`, `email`, `url`, `pattern`), and the
//! whole check that omp makes of the `data` it is sent. omp THROWS at an answer that fails it (the tool of the agent fails and the person's turn is wasted), so a rule that
//! is broken must be found here, where the person can still be asked again.
//!
//! The one rule that cannot be the same is `pattern`: omp compiles it as a JavaScript regular expression, and here it is a Rust one (and only in a build with the window);
//! a pattern that does not compile here is left unchecked, as omp leaves one that does not compile there.
//!
//! A card of a `<booldeck>` (omp 19.4) is a name of the form that takes a true or a false and nothing else, and has no name in the data where it was skipped; the check of it is
//! Cursio's own reading of omp's wire comment (`rpc-wire.generated.ts`: "a `<booldeck>` card's boolean (skipped cards omitted)"), as the rest of omp's check was not read for 19.4.

use std::collections::{BTreeSet, HashMap, HashSet};

use serde_json::{Map, Value, json};

use super::model::{Choice, Field, Form, Text};

/// The value that a choice gives for the options that are ticked (by their place) and the words of the person's own: the typed words stand in the place of a radio's value, or
/// join the list of a checkbox group. None where the choice gives nothing (a blank "other" is no answer). omp's `choiceValue`.
pub(super) fn choice_value(field: &Choice, checked: &BTreeSet<usize>, other: Option<&str>) -> Option<Value> {
    let typed = if field.other { other.map(str::trim).filter(|words| !words.is_empty()) } else { None };
    let values: Vec<&str> = field.options.iter().enumerate().filter(|(at, option)| checked.contains(at) && !option.disabled).map(|(_, option)| option.value.as_str()).collect();
    if field.is_array() {
        let mut list: Vec<Value> = values.iter().map(|value| json!(value)).collect();
        if let Some(typed) = typed {
            list.push(json!(typed));
        }
        return Some(Value::Array(list));
    }
    typed.map(|typed| json!(typed)).or_else(|| values.first().map(|value| json!(value)))
}

/// The value that a line of text gives: a number for a `number` or `range` that holds one, else the text. omp's `textValue`.
pub(super) fn text_value(field: &Text, text: &str) -> Value {
    if field.numeric()
        && !text.trim().is_empty()
        && let Some(number) = js_number(text)
    {
        return number_value(number);
    }
    Value::String(text.to_string())
}

/// What `Number(text)` gives where it gives a number that is finite.
fn js_number(text: &str) -> Option<f64> {
    let text = text.trim();
    if text.is_empty() {
        return None;
    }
    text.parse::<f64>().ok().filter(|number| number.is_finite())
}

/// A number as JSON has it: whole where it is whole, as `JSON.stringify` writes it.
fn number_value(number: f64) -> Value {
    if number.fract() == 0.0 && number.abs() < 9.0e15 {
        return Value::from(number as i64);
    }
    serde_json::Number::from_f64(number).map_or(Value::Null, Value::Number)
}

/// A number the way a person reads it: `5`, not `5.0`.
fn said(number: f64) -> String {
    if number.fract() == 0.0 && number.abs() < 9.0e15 { format!("{}", number as i64) } else { format!("{number}") }
}

/// What `String(value)` gives for a value of a text field.
pub(super) fn js_string(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Number(number) => number.as_i64().map_or_else(|| number.as_f64().map_or_else(|| number.to_string(), said), |whole| whole.to_string()),
        other => other.to_string(),
    }
}

/// How long JavaScript says the text is: its UTF-16 units.
fn length(text: &str) -> f64 {
    text.encode_utf16().count() as f64
}

/// Why `value` is no answer for `field`, in words; none when it is one. omp's `fieldError`: its rules, in its order, and its words.
pub(super) fn field_error(field: &Field, value: Option<&Value>) -> Option<String> {
    let field = match field {
        Field::Choice(choice) => {
            let empty = match value {
                None => true,
                Some(Value::Array(list)) => list.is_empty(),
                Some(_) => false,
            };
            if !choice.required || !empty {
                return None;
            }
            return Some(if choice.is_array() { tr!("Select at least one") } else { tr!("Required") }.to_string());
        }
        Field::Text(text) => text,
    };
    let text = value.map(js_string).unwrap_or_default();
    if text.trim().is_empty() {
        return field.required.then(|| tr!("Required").to_string());
    }
    if field.numeric() {
        let Some(number) = js_number(&text) else {
            return Some(tr!("Enter a number").to_string());
        };
        if let Some(least) = field.min
            && number < least
        {
            return Some(tr_f!("Must be at least {least}", least = said(least)));
        }
        if let Some(most) = field.max
            && number > most
        {
            return Some(tr_f!("Must be at most {most}", most = said(most)));
        }
    }
    if let Some(least) = field.min_length
        && length(&text) < least
    {
        return Some(tr_f!("Needs at least {least} characters", least = said(least)));
    }
    if let Some(most) = field.max_length
        && length(&text) > most
    {
        return Some(tr_f!("At most {most} characters", most = said(most)));
    }
    if field.kind == "email" && !looks_like_email(&text) {
        return Some(tr!("Enter an email address").to_string());
    }
    if field.kind == "url" && !can_parse_url(&text) {
        return Some(tr!("Enter a full URL").to_string());
    }
    if let Some(pattern) = field.pattern.as_deref().filter(|pattern| !pattern.is_empty())
        && pattern_matches(pattern, &text) == Some(false)
    {
        let shown = if pattern.encode_utf16().count() > 40 { format!("{}\u{2026}", crate::graphemes::head(pattern, 39)) } else { pattern.to_string() };
        return Some(tr_f!("Must match {pattern}", pattern = shown));
    }
    None
}

/// `^[^\s@]+@[^\s@]+$`: one `@` with something on each side, and no space anywhere.
fn looks_like_email(text: &str) -> bool {
    let mut sides = text.split('@');
    let (Some(local), Some(domain), None) = (sides.next(), sides.next(), sides.next()) else {
        return false;
    };
    let plain = |side: &str| !side.is_empty() && !side.chars().any(|ch| ch.is_whitespace() || ch == '\u{feff}');
    plain(local) && plain(domain)
}

/// Whether `new URL(text)` reads it: a scheme, and for the schemes of the web a host. Where the rules of the standard are not kept to the letter, they are kept too wide and not
/// too narrow: omp has the last word at the answer.
fn can_parse_url(text: &str) -> bool {
    let cleaned: String = text.trim_matches(|ch: char| ch <= ' ').chars().filter(|ch| !matches!(ch, '\t' | '\n' | '\r')).collect();
    let Some(colon) = cleaned.find(':') else {
        return false;
    };
    let scheme = &cleaned[..colon];
    let mut letters = scheme.chars();
    if !(letters.next().is_some_and(|first| first.is_ascii_alphabetic()) && letters.all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '+' | '-' | '.'))) {
        return false;
    }
    if !matches!(scheme.to_ascii_lowercase().as_str(), "http" | "https" | "ws" | "wss" | "ftp") {
        return true;
    }
    let after = cleaned[colon + 1..].trim_start_matches(['/', '\\']);
    let authority = after.split(['/', '\\', '?', '#']).next().unwrap_or("");
    let host_port = authority.rsplit('@').next().unwrap_or("");
    let (host, port) = if host_port.starts_with('[') {
        match host_port.find(']') {
            Some(end) => (&host_port[..=end], host_port[end + 1..].strip_prefix(':')),
            None => (host_port, None),
        }
    } else {
        match host_port.rsplit_once(':') {
            Some((host, port)) => (host, Some(port)),
            None => (host_port, None),
        }
    };
    if host.is_empty() || host.chars().any(|ch| ch.is_whitespace() || ch.is_control() || matches!(ch, '#' | '%' | '<' | '>' | '^' | '|' | '\\')) {
        return false;
    }
    port.is_none_or(|port| port.is_empty() || (port.chars().all(|ch| ch.is_ascii_digit()) && port.parse::<u32>().is_ok_and(|port| port <= 65_535)))
}

/// Whether the text matches the whole of the pattern, as a pattern of an `input` does (`^(?:pattern)$`); none where it cannot be said (a pattern that does not compile here, or a
/// build with no window, which has no regular expressions: `host`).
fn pattern_matches(pattern: &str, text: &str) -> Option<bool> {
    crate::host::pattern_matches(pattern, text)
}

/// `JSON.stringify` of a name, as omp words its errors with it.
fn quoted(text: &str) -> String {
    serde_json::to_string(text).unwrap_or_default()
}

/// The value that a choice takes from what was submitted for its name (omp's `parseFormChoice`): each entry must be one of the options that can be chosen, and one entry that
/// is none may be the words of the person's own where the choice has them. A list for a group of checkboxes or a `select multiple`, one string for any other choice.
fn parse_choice(field: &Choice, value: Option<&Value>) -> Result<Option<Value>, String> {
    let label = quoted(&field.name);
    // Nothing submitted is nothing ticked: an empty list for a choice that gives a list.
    let Some(value) = value else {
        return Ok(choice_value(field, &BTreeSet::new(), None));
    };
    let array = field.is_array();
    let shape = if array { "an array of strings" } else { "one string, not an array" };
    if array != value.is_array() {
        return Err(format!("Form field {label} must carry {shape}"));
    }
    let entries: Vec<&Value> = match value {
        Value::Array(items) => items.iter().collect(),
        single => vec![single],
    };
    let mut checked = BTreeSet::new();
    let mut other: Option<String> = None;
    for entry in entries {
        let Some(entry) = entry.as_str() else {
            return Err(format!("Form field {label} must carry {shape}"));
        };
        // An option that can be chosen is preferred, so that a disabled one with the same value before it does not hide it.
        let enabled = field.options.iter().position(|option| !option.disabled && option.value == entry);
        let at = enabled.or_else(|| field.options.iter().position(|option| option.value == entry));
        if let Some(at) = at
            && field.options[at].disabled
        {
            return Err(format!("Form field {label} carries disabled option {}", quoted(entry)));
        }
        match at {
            Some(at) if !checked.contains(&at) => {
                checked.insert(at);
            }
            None if field.other && other.is_none() => other = Some(entry.to_string()),
            _ => return Err(format!("Form field {label} carries unexpected value {}", quoted(entry))),
        }
    }
    Ok(choice_value(field, &checked, other.as_deref()))
}

/// `parse_choice` where the form also has a hidden input of the name: the value that echoes it is no selection where it cannot be the answer (omp's
/// `parseChoiceOrHiddenFallback`).
fn parse_choice_or_hidden(field: &Choice, value: Option<&Value>, hidden: Option<&str>) -> Result<Option<Value>, String> {
    let Some(hidden) = hidden else {
        return parse_choice(field, value);
    };
    let echo = match value {
        Some(Value::Array(list)) => list.iter().position(|entry| entry.as_str() == Some(hidden)),
        Some(Value::String(one)) if one == hidden => Some(0),
        _ => None,
    };
    let Some(echo) = echo else {
        return parse_choice(field, value);
    };
    let without = match value {
        Some(Value::Array(list)) => {
            let mut list = list.clone();
            list.remove(echo);
            Some(Value::Array(list))
        }
        _ => None,
    };
    if matches!(value, Some(Value::Array(_))) && !field.options.iter().any(|option| option.value == hidden) {
        return parse_choice(field, without.as_ref());
    }
    parse_choice(field, value).or_else(|_| parse_choice(field, without.as_ref()))
}

/// The value that a line of text takes from what was submitted: a string, or a number for a `number` or `range`; nothing submitted is empty.
fn parse_text(field: &Text, value: Option<&Value>) -> Result<Option<Value>, String> {
    let Some(value) = value else {
        return Ok(Some(text_value(field, "")));
    };
    match value {
        Value::String(text) => Ok(Some(text_value(field, text))),
        Value::Number(number) if field.numeric() && number.as_f64().is_some_and(f64::is_finite) => Ok(Some(text_value(field, &js_string(value)))),
        _ => Err(format!("Form field {} must carry a string{}", quoted(&field.name), if field.numeric() { " or a number" } else { "" })),
    }
}

/// A field that does not do: its name, and why.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Problem {
    pub name: String,
    pub words: String,
}

/// omp's whole check of the `data` that it is sent for a form (`parseFormDialogResponse`), kept to the letter: a name that the form does not have, a value of the wrong shape, an
/// option that is disabled or twice, and the rules of every field. Gives the data that omp ends with (its hidden values and the answers) or every problem that it would stop at.
pub(super) fn check(form: &Form, submitted: &Map<String, Value>) -> Result<Map<String, Value>, Vec<Problem>> {
    let named: Vec<&Field> = form.fields.iter().filter(|field| !field.name().is_empty()).collect();
    let hidden: HashMap<&str, &str> = form.hidden.iter().map(|(name, value)| (name.as_str(), value.as_str())).collect();
    let cards = form.asked_cards();
    let mut known: HashSet<&str> = named.iter().map(|field| field.name()).collect();
    known.extend(hidden.keys().copied());
    known.extend(cards.iter().map(|&place| form.cards[place].name.as_str()));
    let mut problems: Vec<Problem> = Vec::new();
    for name in submitted.keys() {
        if !known.contains(name.as_str()) {
            problems.push(Problem { name: name.clone(), words: format!("Form dialog data carries unknown field {}", quoted(name)) });
        }
    }
    let mut data: Map<String, Value> = Map::new();
    for (name, value) in &form.hidden {
        data.insert(name.clone(), json!(value));
    }
    // One entry answers every field of its name, as in the data of an HTML form; the names go in the order in which the form first has them.
    let mut order: Vec<&str> = Vec::new();
    let mut by_name: HashMap<&str, Vec<&Field>> = HashMap::new();
    for field in &named {
        let fields = by_name.entry(field.name()).or_default();
        if fields.is_empty() {
            order.push(field.name());
        }
        fields.push(field);
    }
    for name in order {
        let fields = &by_name[name];
        let entry = submitted.get(name);
        let echo = hidden.get(name).copied();
        let mut mismatch: Option<String> = None;
        let mut values: Vec<(&Field, Option<Value>, bool)> = Vec::new();
        let mut broken = false;
        for field in fields {
            let tried = match field {
                Field::Choice(choice) => parse_choice_or_hidden(choice, entry, echo),
                Field::Text(text) => parse_text(text, entry),
            };
            match tried {
                Ok(value) => values.push((field, value, true)),
                Err(words) => {
                    // Only a field that shares its name may decline the entry; a lone field's mismatch fails the answer.
                    if fields.len() == 1 {
                        problems.push(Problem { name: name.to_string(), words });
                        broken = true;
                        break;
                    }
                    mismatch.get_or_insert(words);
                    let empty = match field {
                        Field::Choice(choice) => parse_choice(choice, None),
                        Field::Text(text) => parse_text(text, None),
                    };
                    values.push((field, empty.unwrap_or(None), false));
                }
            }
        }
        if broken {
            continue;
        }
        if !values.iter().any(|(_, _, carried)| *carried) {
            problems.push(Problem { name: name.to_string(), words: mismatch.unwrap_or_default() });
            continue;
        }
        for (field, value, carried) in values {
            if let Some(words) = field_error(field, value.as_ref()) {
                problems.push(Problem { name: name.to_string(), words });
                break;
            }
            if carried && let Some(value) = value {
                data.insert(name.to_string(), value);
            }
        }
    }
    // A card of a deck takes a true or a false and nothing else; no entry is a card that was skipped, and the answer has no name for it.
    for &place in &cards {
        let name = form.cards[place].name.as_str();
        match submitted.get(name) {
            None => {}
            Some(Value::Bool(verdict)) => {
                data.insert(name.to_string(), Value::Bool(*verdict));
            }
            Some(_) => problems.push(Problem { name: name.to_string(), words: format!("Form field {} must carry true or false", quoted(name)) }),
        }
    }
    if problems.is_empty() { Ok(data) } else { Err(problems) }
}
