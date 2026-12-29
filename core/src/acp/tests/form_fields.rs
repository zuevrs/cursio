//! A form of more fields than anybody is asked in one card (`elicit::MOST_FIELDS`) is cut there (b2831): the first fields are asked, and one line in the Thread says
//! how many were left out. A form that the agent builds from a list it read (a folder's files, a table's columns) has as many fields as the list has rows, and each
//! of them was a card.

use super::*;
use crate::elicit::MOST_FIELDS;

/// A form of `count` questions of two answers each, whose keys sort in the order of the numbers.
fn form_of_fields(id: u64, count: usize) -> Value {
    let properties: serde_json::Map<String, Value> = (0..count)
        .map(|n| (format!("q{n:04}"), json!({"type": "string", "title": format!("Question {n}?"), "oneOf": [{"const": "a", "title": "A"}, {"const": "b", "title": "B"}]})))
        .collect();
    json!({"jsonrpc": "2.0", "id": id, "method": "elicitation/create", "params": {
        "mode": "form", "sessionId": "s1", "message": "Many questions.",
        "requestedSchema": {"type": "object", "properties": properties},
    }})
}

#[test]
fn a_form_of_more_fields_than_the_bound_is_read_as_its_first_fields_and_no_more() {
    let params = &form_of_fields(7, MOST_FIELDS + 70)["params"];
    let form = crate::elicit::form_of(params).expect("a form that can be asked");
    assert!(form.fields.len() <= MOST_FIELDS, "{} fields are asked, and the bound is {MOST_FIELDS}", form.fields.len());
    assert_eq!(form.fields.first().map(|field| field.title.as_str()), Some("Question 0?"), "the fields that are kept are the first");

    let small = crate::elicit::form_of(&form_of_fields(8, MOST_FIELDS)["params"]).expect("a form that can be asked");
    assert_eq!(small.fields.len(), MOST_FIELDS, "a form that is at the bound is asked whole");
}

#[test]
fn a_form_that_is_cut_at_the_bound_says_so_in_one_line_in_the_thread() {
    let mut talk = hostile::at_work();
    talk.hears(form_of_fields(7, MOST_FIELDS + 70));
    let told = talk.heard();
    let notes: Vec<&str> = told.iter().filter_map(|event| match event { chat::Event::Note { text, bad: false } => Some(text.as_str()), _ => None }).collect();
    let all = MOST_FIELDS + 70;
    assert_eq!(
        notes,
        vec![format!("The agent asked {all} questions at once. The first {MOST_FIELDS} are asked and 70 are left out.")],
        "one quiet line says what was cut: {told:?}"
    );
    assert_eq!(talk.engine.asks.len(), 1, "the form is asked, as the first of its fields");

    // A form that is not cut says nothing.
    let mut talk = hostile::at_work();
    talk.hears(form_of_fields(9, MOST_FIELDS));
    let told = talk.heard();
    assert!(told.iter().all(|event| !matches!(event, chat::Event::Note { .. })), "{told:?}");
}
