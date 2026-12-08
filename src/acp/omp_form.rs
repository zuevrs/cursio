//! omp 19.1.0 asks the questions of its `ask` tool as ONE `extension_ui_request` with `method: "form"` and an HTML `<form>` in `html`, and takes the answer as one
//! `extension_ui_response` whose `data` is an object of the form's own control names (`{"cancelled": true}` answers nothing). This is the whole of that, as far as it
//! does not need the bridge: the form read from its HTML (`model`, with `html` under it), the card that Cursio asks it by, and the answer that goes back (`answer`).
//!
//! The card is the one that every agent's questions get: an `elicitation/create` of a schema with a property for each field, asked one field after the other (`elicit`,
//! the engine's `asks`). A radio group or a `select` is a choice of one, a group of checkboxes is a choice of many, a single checkbox is a yes or a no, and a line of text
//! or a number is a line of text or a number. A group of two options or more that has no option that says `Other` is given a line of words of the person's own beside
//! it (the property `qN__other`, which the card shows as the row `Other`). The words around a field come with it: the question is the text before it (omp's
//! `fieldQuestions`) and the rest of the text is the note under it (`fieldContexts`).
//!
//! A `<booldeck>` (omp 19.4: yes/no cards that its own window has a person swipe) is asked the same way, one row for each card and no new control: the card is a choice between
//! the two words that its deck gives its sides (`Yes` and `No` where it gives none), headed by the card's question, with the rest of the card under it and the words that stand
//! around the deck over all of them. The property is not required, so a card that is left alone is a card that was skipped, and the answer has nothing under its name; omp is sent
//! `true` or `false` under the name of each card that was answered, as its own window sends them.
//!
//! omp THROWS at an answer that breaks a rule of the form (the tool of the agent fails, and the person's turn is lost), so every rule is checked here before an answer is sent
//! (`answer::check` is omp's own check, kept to the letter). A field that breaks one is asked again, with the rule in words, and only the fields that broke one; what was
//! answered well is kept. After `MOST_ROUNDS` of that the form is let go of with a line that says why. The names that the answer carries are the form's own by construction:
//! every field is asked by `qN`, and the answer is made from the form and never from what the card says the names are.

mod answer;
mod html;
mod model;

use std::collections::BTreeSet;

use serde_json::{Map, Value, json};

use answer::{Problem, check, choice_value, text_value};
use model::{Choice, DeckCard, Field, Form, Text};

/// How many times a form is asked again for fields that broke a rule before it is let go of.
const MOST_ROUNDS: u8 = 4;
/// The longest question or note of a card, in letters: a form is asked to be read, and a page of text in a note is not read.
const MOST_QUESTION: usize = 400;
const MOST_NOTE: usize = 4_000;
const MOST_OPTION: usize = 300;

/// A form that is asked again: the fields that broke a rule, and what was answered well.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Retry {
    /// How many times the form was asked again, this one included.
    pub round: u8,
    /// The fields asked again (by their place in the form) and the rule that each broke.
    pub again: Vec<(usize, String)>,
    /// The answers of the fields that did not break one, by name, as omp is sent them.
    pub held: Map<String, Value>,
}

/// What the card asks: the words that head it and the schema of its fields.
#[derive(Debug, Clone, PartialEq)]
pub struct Card {
    pub message: String,
    pub schema: Value,
}

/// What came of the answer to a card.
#[derive(Debug, Clone, PartialEq)]
pub enum Answered {
    /// The data to send to omp.
    Data(Map<String, Value>),
    /// Nothing is answered: omp is told so.
    Cancelled,
    /// Some fields broke a rule: they are asked again (`retry`), and `lines` tell the Thread which and why.
    Again { retry: Retry, lines: Vec<String> },
    /// The form cannot be answered (the same fields break their rules again and again, or one breaks a rule that cannot be mended by asking): omp is told that nothing was
    /// answered, and the Thread is told why in these words.
    Gave(String),
}

/// The key that a field is asked by in the card's schema: its place in the form, so that no name of the page, hostile or not, is ever a key.
fn key_of(field: usize) -> String {
    format!("q{field}")
}

/// The key that a card of the deck is asked by: its place among the cards, so that no name of the page is ever a key here either (and never `qN`).
fn card_key_of(card: usize) -> String {
    format!("c{card}")
}

/// The cards of the deck that a card asks: all that can be asked. A form that is asked again for fields that broke a rule asks no card again: each was answered, or skipped, the first
/// time, and what was answered is held.
fn cards_in(form: &Form, retry: Option<&Retry>) -> Vec<usize> {
    if retry.is_some() { Vec::new() } else { form.asked_cards() }
}

/// What the card asks for one card of the deck: a choice of one between the words of its two sides, `yes` first, with no default, so that nothing is chosen until the person chooses.
fn property_of_card(card: &DeckCard, question: &str, note: &str) -> Value {
    let mut schema = json!({
        "type": "string",
        "title": question,
        "oneOf": [{"const": "yes", "title": cut(&card.yes, MOST_OPTION)}, {"const": "no", "title": cut(&card.no, MOST_OPTION)}],
    });
    if !note.is_empty() {
        schema["description"] = json!(cut(note, MOST_NOTE));
    }
    schema
}

/// The fields that are asked, by their place in the form, in its order: a field that has a name, the first of each name, and a choice that has an option that can be chosen.
fn askable(form: &Form) -> Vec<usize> {
    let mut seen: std::collections::HashSet<&str> = std::collections::HashSet::new();
    let mut asked = Vec::new();
    for (place, field) in form.fields.iter().enumerate() {
        let name = field.name();
        if name.is_empty() || seen.contains(name) {
            continue;
        }
        if let Field::Choice(choice) = field
            && choice.options.iter().all(|option| option.disabled)
        {
            continue;
        }
        seen.insert(name);
        asked.push(place);
    }
    asked
}

/// The fields that a card asks: all that can be, or those of a form that is asked again.
fn asked_in(form: &Form, retry: Option<&Retry>) -> Vec<usize> {
    let all = askable(form);
    match retry {
        None => all,
        Some(retry) => {
            let again: std::collections::HashSet<usize> = retry.again.iter().map(|(place, _)| *place).collect();
            all.into_iter().filter(|place| again.contains(place)).collect()
        }
    }
}

/// A count of letters that an attribute said, where it said a whole one.
fn letters(count: Option<f64>) -> Option<u64> {
    count.filter(|count| *count >= 0.0 && count.fract() == 0.0 && *count <= 1.0e9).map(|count| count as u64)
}

/// A number for a schema: whole where it is whole.
fn number(value: f64) -> Value {
    if value.fract() == 0.0 && value.abs() < 9.0e15 { Value::from(value as i64) } else { serde_json::Number::from_f64(value).map_or(Value::Null, Value::Number) }
}

fn cut(text: &str, most: usize) -> String {
    crate::graphemes::head(text, most).to_string()
}

/// The words of an option: its label on one line, or its value, or its place where it has neither.
fn words_of(option: &model::Opt, place: usize) -> String {
    let label = model::one_line(&option.label);
    let words = if label.is_empty() { model::one_line(&option.value) } else { label };
    if words.is_empty() { tr_f!("Choice {number}", number = place + 1) } else { cut(&words, MOST_OPTION) }
}

/// A single checkbox: a choice of many that has one option, which omp answers with its value or with nothing.
fn is_single(choice: &Choice) -> bool {
    choice.multi && choice.options.len() == 1
}

/// What the card asks for one field: its schema, and the schema of the line of words beside it where it has one.
fn property_of(field: &Field, question: &str, note: &str) -> (Value, Option<Value>) {
    let mut note = note.to_string();
    match field {
        Field::Choice(choice) => {
            let enabled: Vec<(usize, &model::Opt)> = choice.options.iter().enumerate().filter(|(_, option)| !option.disabled).collect();
            let mut schema = if is_single(choice) {
                // The one option is what the person agrees to: where the question is not its words, they stand under the question.
                let words = words_of(&choice.options[0], 0);
                if words != question && !note.contains(&words) {
                    note = if note.is_empty() { words } else { format!("{words}\n\n{note}") };
                }
                json!({"type": "boolean", "title": question, "default": choice.options[0].checked})
            } else {
                let one_of: Vec<Value> = enabled.iter().map(|(place, option)| json!({"const": place.to_string(), "title": words_of(option, *place)})).collect();
                if choice.is_array() {
                    let ticked: Vec<Value> = enabled.iter().filter(|(_, option)| option.checked).map(|(place, _)| json!(place.to_string())).collect();
                    let mut schema = json!({"type": "array", "title": question, "items": {"anyOf": one_of}});
                    if !ticked.is_empty() {
                        schema["default"] = Value::Array(ticked);
                    }
                    schema
                } else {
                    let mut schema = json!({"type": "string", "title": question, "oneOf": one_of});
                    if let Some((place, _)) = enabled.iter().find(|(_, option)| option.checked) {
                        schema["default"] = json!(place.to_string());
                    }
                    schema
                }
            };
            if !note.is_empty() {
                schema["description"] = json!(cut(&note, MOST_NOTE));
            }
            let other = choice.other.then(|| json!({"type": "string", "title": "Other (type your own)"}));
            (schema, other)
        }
        Field::Text(text) => {
            if !text.placeholder.trim().is_empty() && model::one_line(&text.placeholder) != question {
                note = if note.is_empty() { text.placeholder.trim().to_string() } else { format!("{note}\n\n{}", text.placeholder.trim()) };
            }
            let mut schema = if text.numeric() {
                let mut schema = json!({"type": "number", "title": question});
                if let Some(least) = text.min {
                    schema["minimum"] = number(least);
                }
                if let Some(most) = text.max {
                    schema["maximum"] = number(most);
                }
                if let Value::Number(_) = text_value(text, &text.value) {
                    schema["default"] = text_value(text, &text.value);
                }
                schema
            } else {
                let mut schema = json!({"type": "string", "title": question});
                if !text.value.is_empty() {
                    schema["default"] = json!(text.value);
                }
                if let Some(least) = letters(text.min_length) {
                    schema["minLength"] = json!(least);
                }
                if let Some(most) = letters(text.max_length) {
                    schema["maxLength"] = json!(most);
                }
                // A password is typed masked and kept out of the Thread: JSON Schema's own word for it.
                if text.kind == "password" {
                    schema["writeOnly"] = json!(true);
                }
                schema
            };
            if !note.is_empty() {
                schema["description"] = json!(cut(&note, MOST_NOTE));
            }
            (schema, None)
        }
    }
}

/// The card that a form is asked by, or none where nothing in it can be asked. `retry` is a form that comes back for the fields that broke a rule: only those are asked, each with
/// its rule at the head of its note.
pub fn card(page: &str, retry: Option<&Retry>) -> Option<Card> {
    let form = model::read(page);
    let asked = asked_in(&form, retry);
    let deck = cards_in(&form, retry);
    if asked.is_empty() && deck.is_empty() {
        return None;
    }
    let questions = model::questions(&form);
    let contexts = model::contexts(&form);
    let mut properties = Map::new();
    let mut required = Vec::new();
    let broken: std::collections::HashMap<usize, &str> = retry.map(|retry| retry.again.iter().map(|(place, why)| (*place, why.as_str())).collect()).unwrap_or_default();
    for &place in &asked {
        let question = cut(questions.get(place).map_or("", String::as_str), MOST_QUESTION);
        let mut note = contexts.get(place).cloned().unwrap_or_default();
        if let Some(why) = broken.get(&place) {
            note = if note.is_empty() { (*why).to_string() } else { format!("{why}\n\n{note}") };
        }
        let (schema, other) = property_of(&form.fields[place], &question, &note);
        let key = key_of(place);
        if let Some(other) = other {
            properties.insert(format!("{key}__other"), other);
        }
        properties.insert(key.clone(), schema);
        // What the page requires is what the card requires: a field that it does not may be skipped (`elicit::Field::optional`), and the answer then has nothing for it.
        if form.fields[place].required() {
            required.push(Value::String(key));
        }
    }
    // A card of the deck is a row that the page does not require, so that it can be skipped like any such field.
    for &place in &deck {
        let card = &form.cards[place];
        let question = cut(&model::card_question(card), MOST_QUESTION);
        properties.insert(card_key_of(place), property_of_card(card, &question, &model::card_context(card)));
    }
    // The words around a deck head the card, as they head the form in omp's own window: a deck has no field to carry them (the words around fields are the notes of the fields).
    let prose = if asked.is_empty() { cut(&model::prose(&form), MOST_QUESTION) } else { String::new() };
    let message = match (asked.as_slice(), deck.as_slice()) {
        _ if !prose.is_empty() => prose,
        ([only], []) => cut(questions.get(*only).map_or("", String::as_str), MOST_QUESTION),
        ([], [only]) => cut(&model::card_question(&form.cards[*only]), MOST_QUESTION),
        _ => format!("Answer {} questions", asked.len() + deck.len()),
    };
    Some(Card { message, schema: json!({"type": "object", "properties": properties, "required": required}) })
}

/// What the person answered for a choice, as omp is sent it: the options that the card ticked (by the place that it was asked by) and the words of their own.
fn entry_of_choice(choice: &Choice, content: &Map<String, Value>, key: &str) -> Option<Value> {
    let words = content.get(&format!("{key}__other")).and_then(Value::as_str);
    let given = content.get(key);
    if is_single(choice) {
        let yes = given.and_then(Value::as_bool).unwrap_or(false);
        return choice_value(choice, &if yes { BTreeSet::from([0]) } else { BTreeSet::new() }, None);
    }
    // The places that the card sent back; one that is no option of the choice (or one that cannot be chosen) ticks nothing.
    let places: Vec<usize> = match given {
        Some(Value::Array(list)) => list.iter().filter_map(Value::as_str).filter_map(|place| place.parse().ok()).collect(),
        Some(Value::String(place)) => place.parse().ok().into_iter().collect(),
        _ => Vec::new(),
    };
    let mut checked: BTreeSet<usize> = places.into_iter().filter(|place| choice.options.get(*place).is_some_and(|option| !option.disabled)).collect();
    // Words of their own that are the value of an option are that option: omp throws at a value that comes twice (a tick and the same words), and words that stand
    // for the value of a radio are the same as choosing the option.
    let said = words.map(str::trim).filter(|said| !said.is_empty());
    if let Some(at) = said.and_then(|said| choice.options.iter().position(|option| !option.disabled && option.value == said)) {
        if !choice.is_array() {
            checked.clear();
        }
        checked.insert(at);
        return choice_value(choice, &checked, None);
    }
    choice_value(choice, &checked, words)
}

/// What the person answered for a line of text, as omp is sent it.
fn entry_of_text(text: &Text, content: &Map<String, Value>, key: &str) -> Value {
    let words = match content.get(key) {
        Some(Value::String(words)) => words.clone(),
        Some(other @ Value::Number(_)) => answer::js_string(other),
        _ => String::new(),
    };
    text_value(text, &words)
}

/// What a card's answer comes to (`result` is the `elicitation/create` reply: `{"action": "accept", "content": {...}}`, or any other action for an answer that was let go of).
/// Anything but an accepted answer is nothing answered.
pub fn answered(page: &str, retry: Option<&Retry>, result: &Value) -> Answered {
    if result.get("action").and_then(Value::as_str) != Some("accept") {
        return Answered::Cancelled;
    }
    let Some(content) = result.get("content").and_then(Value::as_object) else {
        return Answered::Cancelled;
    };
    let form = model::read(page);
    let asked = asked_in(&form, retry);
    let mut submitted: Map<String, Value> = retry.map(|retry| retry.held.clone()).unwrap_or_default();
    // The lines of text that the page does not require and that the person skipped: nothing was answered for them, and omp's own check would make an empty answer of that.
    let mut skipped: Vec<String> = Vec::new();
    for &place in &asked {
        let key = key_of(place);
        let name = form.fields[place].name().to_string();
        let entry = match &form.fields[place] {
            Field::Choice(choice) => entry_of_choice(choice, content, &key),
            Field::Text(text) if !text.required && !content.contains_key(&key) => {
                skipped.push(name.clone());
                None
            }
            Field::Text(text) => Some(entry_of_text(text, content, &key)),
        };
        match entry {
            Some(entry) => {
                submitted.insert(name, entry);
            }
            None => {
                submitted.remove(&name);
            }
        }
    }
    // A card of the deck is answered `yes` or `no`, as it was asked, and omp is sent `true` or `false` under its name. One that was left alone was skipped: nothing is sent for it.
    for place in cards_in(&form, retry) {
        let name = form.cards[place].name.as_str();
        match content.get(&card_key_of(place)).and_then(Value::as_str) {
            Some("yes") => {
                submitted.insert(name.to_string(), Value::Bool(true));
            }
            Some("no") => {
                submitted.insert(name.to_string(), Value::Bool(false));
            }
            _ => {
                submitted.remove(name);
            }
        }
    }
    let problems = match check(&form, &submitted) {
        Ok(mut data) => {
            // A name that the page also holds as a hidden value keeps that value: only what the person skipped is left out.
            for name in skipped.iter().filter(|name| !form.hidden.iter().any(|(hidden, _)| hidden == *name)) {
                data.remove(name);
            }
            return Answered::Data(data);
        }
        Err(problems) => problems,
    };
    let round = retry.map_or(0, |retry| retry.round).saturating_add(1);
    let questions = model::questions(&form);
    let by_name: std::collections::HashMap<&str, usize> = askable(&form).into_iter().map(|place| (form.fields[place].name(), place)).collect();
    let mut again: Vec<(usize, String)> = Vec::new();
    let mut lines = Vec::new();
    let mut had: std::collections::HashSet<usize> = std::collections::HashSet::new();
    for Problem { name, words } in &problems {
        // Only a field that is asked can be asked again; a rule that is broken by one that is not (a required choice with nothing to choose, a name that the form does not have)
        // cannot be mended by the person.
        let Some(&place) = by_name.get(name.as_str()) else {
            return Answered::Gave(tr_f!("The form could not be answered ({field}: {why}), so it was canceled and the turn is over.", field = name, why = words));
        };
        if had.insert(place) {
            let question = questions.get(place).map_or("", String::as_str);
            lines.push(if question.is_empty() { words.clone() } else { format!("{}: {words}", cut(question, MOST_QUESTION)) });
            again.push((place, words.clone()));
        }
    }
    if round > MOST_ROUNDS {
        let why = lines.join("; ");
        return Answered::Gave(tr_f!("The form could not be answered ({why}), so it was canceled and the turn is over.", why = why));
    }
    let mut held = submitted;
    for (place, _) in &again {
        held.remove(form.fields[*place].name());
    }
    again.sort_by_key(|(place, _)| *place);
    Answered::Again { retry: Retry { round, again, held }, lines }
}