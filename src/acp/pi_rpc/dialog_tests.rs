//! What an extension of pi asks of the person, and what it only tells: through the bridge to the Thread's cards, and the answer back.

use super::stand_in::*;
use super::*;
use crate::acp::tests::ask_of;
use crate::chat;

/// A pi whose run is at work and has said `request`; what the bridge said to the engine is kept for the test.
fn asked(record: Value) -> (Wire, Vec<Message>) {
    let mut wire = Wire::open();
    wire.prompts(3, "go");
    wire.pi_says(agent_start());
    wire.take();
    wire.pi_says(record);
    let said = wire.take();
    (wire, said)
}

/// The id and the parameters of the question that the bridge put to the engine.
fn question(said: &[Message]) -> (Value, Value) {
    said.iter()
        .find_map(|message| match message {
            Message::Request { id, method, params } if method == "elicitation/create" => Some((id.clone(), params.clone())),
            _ => None,
        })
        .unwrap_or_else(|| panic!("a question was put to the engine: {said:?}"))
}

/// The engine's answer to a question, as the Thread gives it when a person picks.
fn accepted(id: &Value, value: Value) -> String {
    json!({"jsonrpc": "2.0", "id": id, "result": {"action": "accept", "content": {"value": value}}}).to_string()
}

fn replies(wire: &Wire) -> Vec<Value> {
    wire.commands_of("extension_ui_response")
}

#[test]
fn a_choice_of_an_extension_is_a_question_of_the_thread_and_the_pick_goes_back() {
    let (mut wire, said) = asked(json!({"type": "extension_ui_request", "id": "u1", "method": "select", "title": "Pick a branch", "options": ["main", "dev"]}));
    let (id, params) = question(&said);
    assert!(params.to_string().contains("Pick a branch"), "{params}");
    assert!(params.to_string().contains("dev"), "{params}");
    assert!(replies(&wire).is_empty(), "pi waits for the person");
    wire.engine_line(&accepted(&id, json!("dev")));
    assert_eq!(replies(&wire), [json!({"type": "extension_ui_response", "id": "u1", "value": "dev"})]);
}

#[test]
fn a_confirmation_is_answered_yes_or_no_and_a_decline_is_a_no() {
    for (answer, confirmed) in [(json!(true), true), (json!(false), false)] {
        let (mut wire, said) = asked(json!({"type": "extension_ui_request", "id": "u2", "method": "confirm", "title": "Run it?", "message": "rm -rf build"}));
        let (id, _) = question(&said);
        wire.engine_line(&accepted(&id, answer));
        assert_eq!(replies(&wire), [json!({"type": "extension_ui_response", "id": "u2", "confirmed": confirmed})]);
    }
    let (mut wire, said) = asked(json!({"type": "extension_ui_request", "id": "u3", "method": "confirm", "title": "Run it?", "message": ""}));
    let (id, _) = question(&said);
    wire.engine_line(&json!({"jsonrpc": "2.0", "id": id, "result": {"action": "decline"}}).to_string());
    assert_eq!(replies(&wire), [json!({"type": "extension_ui_response", "id": "u3", "cancelled": true})]);
}

#[test]
fn a_text_that_an_extension_asks_for_is_a_field_and_what_is_typed_goes_back() {
    for method in ["input", "editor"] {
        let (mut wire, said) = asked(json!({"type": "extension_ui_request", "id": "u4", "method": method, "title": "Say it", "placeholder": "words"}));
        let (id, _) = question(&said);
        wire.engine_line(&accepted(&id, json!("some words")));
        assert_eq!(replies(&wire), [json!({"type": "extension_ui_response", "id": "u4", "value": "some words"})], "{method}");
    }
}

#[test]
fn a_question_that_is_refused_or_never_answered_well_is_a_cancel_for_pi() {
    let (mut wire, said) = asked(json!({"type": "extension_ui_request", "id": "u5", "method": "select", "title": "Pick", "options": ["a"]}));
    let (id, _) = question(&said);
    wire.engine_line(&json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32603, "message": "the window went away"}}).to_string());
    assert_eq!(replies(&wire), [json!({"type": "extension_ui_response", "id": "u5", "cancelled": true})]);
    // The same answer twice, and an answer to a question that was never put, are nothing.
    wire.engine_line(&json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32603, "message": "again"}}).to_string());
    wire.engine_line(&json!({"jsonrpc": "2.0", "id": 424242, "result": {"action": "accept", "content": {"value": "x"}}}).to_string());
    assert_eq!(replies(&wire).len(), 1);
}

#[test]
fn what_an_extension_tells_is_a_note_a_title_or_the_composer_and_what_only_a_screen_shows_is_dropped() {
    let mut wire = Wire::open();
    for (kind, level) in [(Some("info"), "info"), (Some("warning"), "warning"), (Some("error"), "error"), (None, "info")] {
        let mut record = json!({"type": "extension_ui_request", "id": "n1", "method": "notify", "message": "heads up"});
        if let Some(kind) = kind {
            record["notifyType"] = json!(kind);
        }
        wire.pi_says(record);
        let updates = wire.updates();
        assert_eq!((updates[0]["sessionUpdate"].as_str(), updates[0]["level"].as_str(), updates[0]["message"].as_str()), (Some("notice"), Some(level), Some("heads up")));
    }
    wire.pi_says(json!({"type": "extension_ui_request", "id": "t1", "method": "setTitle", "title": "pi - the project"}));
    wire.pi_says(json!({"type": "extension_ui_request", "id": "e1", "method": "set_editor_text", "text": "/review "}));
    let updates = wire.updates();
    assert_eq!((updates[0]["sessionUpdate"].as_str(), updates[0]["title"].as_str()), (Some("session_info_update"), Some("pi - the project")));
    assert_eq!((updates[1]["sessionUpdate"].as_str(), updates[1]["text"].as_str()), (Some("set_editor_text"), Some("/review ")));
    wire.pi_says(json!({"type": "extension_ui_request", "id": "s1", "method": "setStatus", "statusKey": "k", "statusText": "busy"}));
    wire.pi_says(json!({"type": "extension_ui_request", "id": "w1", "method": "setWidget", "widgetKey": "k", "widgetLines": ["a"]}));
    assert!(wire.take().is_empty());
    assert!(wire.wrote.is_empty(), "nothing that is only told is answered: pi does not wait for it");
}

#[test]
fn a_question_that_cannot_be_shown_is_cancelled_at_once_so_that_the_run_is_not_held() {
    // A choice with nothing to choose from, and a question that cannot be read at all.
    for record in [
        json!({"type": "extension_ui_request", "id": "q1", "method": "select", "title": "Pick", "options": []}),
        json!({"type": "extension_ui_request", "id": "q2", "method": "select", "options": ["a"]}),
        json!({"type": "extension_ui_request", "id": "q3", "method": "confirm"}),
    ] {
        let id = record["id"].as_str().unwrap().to_string();
        let (wire, said) = asked(record);
        assert!(said.iter().all(|message| !matches!(message, Message::Request { .. })), "nothing is put to the person: {said:?}");
        assert_eq!(replies(&wire), [json!({"type": "extension_ui_response", "id": id, "cancelled": true})]);
    }
    // What is not a dialog and is not known is left alone: pi does not wait for it.
    let (wire, said) = asked(json!({"type": "extension_ui_request", "id": "x1", "method": "somethingNew", "title": "?"}));
    assert!(said.is_empty());
    assert!(replies(&wire).is_empty());
}

#[test]
fn a_flood_of_questions_is_bounded_and_the_rest_are_cancelled() {
    let mut wire = Wire::open();
    wire.prompts(3, "go");
    wire.pi_says(agent_start());
    for n in 0..40 {
        wire.pi_says(json!({"type": "extension_ui_request", "id": format!("f{n}"), "method": "confirm", "title": "again?", "message": ""}));
    }
    let shown = wire.take().iter().filter(|message| matches!(message, Message::Request { method, .. } if method == "elicitation/create")).count();
    assert_eq!(shown, MOST_DIALOGS);
    assert_eq!(replies(&wire).len(), 40 - MOST_DIALOGS, "what could not be shown was given up");
    assert!(replies(&wire).iter().all(|reply| reply["cancelled"] == true));
}

#[test]
fn a_question_through_the_engine_is_a_card_and_the_choice_is_the_answer() {
    let mut rig = Rig::new(Some("go"));
    rig.up();
    rig.talk.heard();
    rig.play(&[agent_start(), json!({"type": "extension_ui_request", "id": "u9", "method": "select", "title": "Deploy where?", "options": ["staging", "production"]})]);
    let told = rig.talk.heard();
    let (ask, _, title, offers) = ask_of(&told);
    assert!(title.contains("Deploy where?"), "{title}");
    assert!(offers.iter().any(|offer| offer == "production"), "{offers:?}");
    let at = offers.iter().position(|offer| offer == "production").unwrap();
    rig.talk.says(chat::Input::Answer { ask, choice: Some(at) });
    rig.serve();
    let answers = rig.commands_of("extension_ui_response");
    assert_eq!(answers.len(), 1, "{:?}", rig.wrote);
    assert_eq!((answers[0]["id"].as_str(), answers[0]["value"].as_str()), (Some("u9"), Some("production")));
}
