//! A field of omp's form that its page does not require can be skipped (b3681): Skip, and Escape, which is the card's Skip (`ask_card::Act::Skip`: both send the one answer of none, as
//! `window_tests/ask_key_hints.rs` has it), leave the field out and go on to the next, and the form is sent with the others. Only a Stop, or a let-go at a field that its page requires, answers the
//! form cancelled, and omp's turn ends with it.

use super::*;
use crate::acp::omp_rpc::OmpRpcBridge;

/// A line of text that the page does not require, then a choice that it does.
const TEXT_THEN_CHOICE: &str = concat!(
    "<form><label>Your name <input name=\"who\"></label>",
    "<fieldset><legend>Which colour?</legend>",
    "<label><input type=\"radio\" name=\"colour\" value=\"Red\" required> Red</label>",
    "<label><input type=\"radio\" name=\"colour\" value=\"Blue\"> Blue</label></fieldset></form>"
);

/// The same, in the other order: the line that is not required is the last.
const CHOICE_THEN_TEXT: &str = concat!(
    "<form><fieldset><legend>Which colour?</legend>",
    "<label><input type=\"radio\" name=\"colour\" value=\"Red\" required> Red</label>",
    "<label><input type=\"radio\" name=\"colour\" value=\"Blue\"> Blue</label></fieldset>",
    "<label>Your name <input name=\"who\"></label></form>"
);

/// A line that the page requires, then one that it does not.
const REQUIRED_THEN_TEXT: &str = "<form><label>Your name <input name=\"who\" required></label><label>Your team <input name=\"team\"></label></form>";

/// Two lines, neither of which the page requires.
const NOTHING_REQUIRED: &str = "<form><label>Your name <input name=\"who\"></label><label>Your team <input name=\"team\"></label></form>";

fn thread() -> Talk {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..chatty() });
    talk.up();
    talk.heard();
    talk
}

/// What the engine asks of the person for the form that the bridge made of `html`: the bridge, which holds the form for omp, and the id of the request that asks it.
fn asked(talk: &mut Talk, html: &str) -> (OmpRpcBridge, Value) {
    let mut bridge = OmpRpcBridge::new();
    let frame = json!({"type": "extension_ui_request", "id": "f1", "method": "form", "html": html, "timeout": 120000}).to_string();
    let (_, told) = bridge.from_rpc(&frame);
    let (id, params) = told
        .iter()
        .find_map(|message| match message {
            Message::Request { id, method, params } if method == "elicitation/create" => Some((id.clone(), params.clone())),
            _ => None,
        })
        .expect("a card was asked of the engine");
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "method": "elicitation/create", "params": params}));
    (bridge, id)
}

/// The card that the person is shown last in what was told: its ask number and its question.
fn card_in(told: &[chat::Event]) -> Option<(u64, String)> {
    told.iter().rev().find_map(|event| match event {
        chat::Event::Ask { id, title, .. } => Some((*id, title.clone())),
        _ => None,
    })
}

/// The answer that the engine sent for the form, if it has.
fn answer_of(talk: &Talk, id: &Value) -> Option<Value> {
    talk.sent.iter().rev().find(|sent| sent["id"] == *id && sent.get("result").is_some()).cloned()
}

/// What omp is sent for the answer of the engine.
fn to_omp(bridge: &mut OmpRpcBridge, answer: &Value) -> Vec<Value> {
    bridge.from_engine(&answer.to_string()).0.iter().map(|line| serde_json::from_str(line).expect("a line of JSON")).collect()
}

/// The next question after an answer of none to the one that was asked: its words, and the ask number that answers it.
fn skipped_to_the_next(talk: &mut Talk, ask: u64) -> (u64, String) {
    talk.says(chat::Input::Answer { ask, choice: None });
    card_in(&talk.heard()).expect("the form goes on to its next question")
}

fn cancelled_frame() -> Value {
    json!({"type": "extension_ui_response", "id": "f1", "cancelled": true})
}

#[test]
fn a_field_that_the_page_does_not_require_is_skipped_by_skip_and_a_stop_or_a_field_that_is_required_lets_the_form_go() {
    // Skip at the line that is not required: the form is still open, asks the choice, and goes to omp with the choice and no name.
    let mut talk = thread();
    let (mut bridge, id) = asked(&mut talk, TEXT_THEN_CHOICE);
    let (ask, title) = card_in(&talk.heard()).expect("the first question");
    assert_eq!(title, "Your name");
    let (ask, title) = skipped_to_the_next(&mut talk, ask);
    assert_eq!(title, "Which colour?", "a skip goes on to the next field");
    assert!(answer_of(&talk, &id).is_none(), "the form is still open after a skip: {:?}", talk.sent);
    assert!(!talk.asks_is_empty());
    talk.says(chat::Input::Answer { ask, choice: Some(1) });
    let answer = answer_of(&talk, &id).expect("the form is answered with the last field");
    assert_eq!(answer["result"]["action"], "accept", "{answer}");
    assert_eq!(answer["result"]["content"], json!({"q1": "1"}), "the answer has the choice and no name");
    assert_eq!(to_omp(&mut bridge, &answer), [json!({"type": "extension_ui_response", "id": "f1", "data": {"colour": "Blue"}})], "omp is sent no name either");
    assert!(talk.asks_is_empty());

    // Skip at the last field, which is not required: the form is sent as it stands, and is not asked back to the field that was skipped.
    let mut talk = thread();
    let (mut bridge, id) = asked(&mut talk, CHOICE_THEN_TEXT);
    let (ask, _) = card_in(&talk.heard()).expect("the first question");
    talk.says(chat::Input::Answer { ask, choice: Some(0) });
    let (ask, title) = card_in(&talk.heard()).expect("the second question");
    assert_eq!(title, "Your name");
    talk.says(chat::Input::Answer { ask, choice: None });
    let answer = answer_of(&talk, &id).expect("the form is answered when its last field is skipped");
    assert_eq!((answer["result"]["action"].as_str(), &answer["result"]["content"]), (Some("accept"), &json!({"q0": "0"})), "{answer}");
    assert_eq!(to_omp(&mut bridge, &answer), [json!({"type": "extension_ui_response", "id": "f1", "data": {"colour": "Red"}})]);

    // A Stop answers the form cancelled, at a field that is not required as at one that is; so does omp's side of it.
    for skipping_first in [false, true] {
        let mut talk = thread();
        let (mut bridge, id) = asked(&mut talk, TEXT_THEN_CHOICE);
        let (ask, _) = card_in(&talk.heard()).expect("the first question");
        if skipping_first {
            skipped_to_the_next(&mut talk, ask);
        }
        talk.says(chat::Input::Cancel);
        let answer = answer_of(&talk, &id).expect("the form is answered by the Stop");
        assert_ne!(answer["result"]["action"], "accept", "a Stop cancels the whole form (after a skip: {skipping_first}): {answer}");
        assert_eq!(to_omp(&mut bridge, &answer), [cancelled_frame()]);
        assert!(talk.asks_is_empty());
    }

    // A let-go at a choice that the page requires is what it was: the whole form is cancelled.
    let mut talk = thread();
    let (mut bridge, id) = asked(&mut talk, TEXT_THEN_CHOICE);
    let (ask, _) = card_in(&talk.heard()).expect("the first question");
    let (ask, title) = skipped_to_the_next(&mut talk, ask);
    assert_eq!(title, "Which colour?");
    talk.says(chat::Input::Answer { ask, choice: None });
    let answer = answer_of(&talk, &id).expect("the form is answered");
    assert_ne!(answer["result"]["action"], "accept", "a let-go at a required choice cancels the form: {answer}");
    assert_eq!(to_omp(&mut bridge, &answer), [cancelled_frame()]);

    // And at a line that the page requires, though the line after it is not.
    let mut talk = thread();
    let (mut bridge, id) = asked(&mut talk, REQUIRED_THEN_TEXT);
    let (ask, title) = card_in(&talk.heard()).expect("the first question");
    assert_eq!(title, "Your name");
    talk.says(chat::Input::Answer { ask, choice: None });
    let answer = answer_of(&talk, &id).expect("the form is answered");
    assert_ne!(answer["result"]["action"], "accept", "a let-go at a required line cancels the form: {answer}");
    assert_eq!(to_omp(&mut bridge, &answer), [cancelled_frame()]);

    // A form in which every field was skipped has nothing in it to send: it is let go of, as it was.
    let mut talk = thread();
    let (mut bridge, id) = asked(&mut talk, NOTHING_REQUIRED);
    let (ask, _) = card_in(&talk.heard()).expect("the first question");
    let (ask, _) = skipped_to_the_next(&mut talk, ask);
    assert!(answer_of(&talk, &id).is_none(), "one skip does not end it");
    talk.says(chat::Input::Answer { ask, choice: None });
    let answer = answer_of(&talk, &id).expect("the form is answered");
    assert_ne!(answer["result"]["action"], "accept", "nothing was answered: {answer}");
    assert_eq!(to_omp(&mut bridge, &answer), [cancelled_frame()]);
}
