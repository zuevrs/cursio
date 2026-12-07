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

// ---- a Stop while an extension's command asks one question after another

/// What the engine says to the bridge when the person presses Stop with a card open, in its own order: the cancel first, and then the card's answer as given up.
fn stopped_with_a_card_open(wire: &mut Wire, stop_id: u64, card: &Value) {
    wire.asks(stop_id, "session/cancel", json!({"sessionId": "s"}));
    wire.engine_line(&json!({"jsonrpc": "2.0", "id": card, "result": {"action": "cancel"}}).to_string());
}

/// A pi that is at work on an extension's command (`/dialogs`): it answers the prompt when the command ends, and the first of its questions is a card, which is returned.
fn at_a_command_that_asks() -> (Wire, Value) {
    let mut wire = Wire::open();
    wire.pi.disposition = Some("handled");
    wire.pi.ignores.insert("prompt".into());
    wire.prompts(3, "/dialogs");
    wire.pi_says(json!({"type": "extension_ui_request", "id": "d1", "method": "select", "title": "Pick a colour", "options": ["red", "green"]}));
    let said = wire.take();
    let (card, _) = question(&said);
    (wire, card)
}

fn cards_in(said: &[Message]) -> usize {
    said.iter().filter(|message| matches!(message, Message::Request { method, .. } if method == "elicitation/create")).count()
}

#[test]
fn a_question_that_comes_after_a_stop_is_given_up_at_once_and_no_card_opens_for_it() {
    for method in ["select", "confirm", "input", "editor"] {
        let (mut wire, card) = at_a_command_that_asks();
        stopped_with_a_card_open(&mut wire, 4, &card);
        assert_eq!(replies(&wire), [json!({"type": "extension_ui_response", "id": "d1", "cancelled": true})], "the card that was open is given up as it always was");
        // The command, which `abort` does not end, asks its next question the moment the first is given up.
        wire.pi_says(json!({"type": "extension_ui_request", "id": "d2", "method": method, "title": "Sure?", "message": "again", "options": ["Yes", "No"]}));
        assert_eq!(cards_in(&wire.take()), 0, "{method}: no card opens after the Stop");
        let all = replies(&wire);
        assert_eq!(all.last(), Some(&json!({"type": "extension_ui_response", "id": "d2", "cancelled": true})), "{method}: it is answered as given up, so that the command goes on to its end");
        assert_eq!(wire.commands_of("abort").len(), 1, "{method}");
    }
}

#[test]
fn the_turn_ends_stopped_when_the_command_runs_out_of_questions_and_a_question_after_that_is_a_card() {
    let (mut wire, card) = at_a_command_that_asks();
    stopped_with_a_card_open(&mut wire, 4, &card);
    for (id, method) in [("d2", "confirm"), ("d3", "input"), ("d4", "editor")] {
        wire.pi_says(json!({"type": "extension_ui_request", "id": id, "method": method, "title": "next", "message": "m"}));
    }
    assert_eq!(cards_in(&wire.take()), 0);
    assert_eq!(replies(&wire).len(), 4, "the open card and the three that came after were each answered once");
    assert_eq!(wire.answers(3), 0, "the turn is the command's and it is not over yet");
    // The command ends, and pi answers the prompt that began it.
    wire.answer_late("prompt");
    assert_eq!(wire.answer(3).and_then(Result::ok), Some(json!({"stopReason": "cancelled"})));
    assert_eq!(wire.answers(3), 1);
    // The next command's first question is a card again: the Stop was of the turn that is over.
    wire.pi.ignores.insert("prompt".into());
    wire.prompts(5, "/dialogs");
    wire.take();
    wire.pi_says(json!({"type": "extension_ui_request", "id": "d5", "method": "select", "title": "Pick again", "options": ["a", "b"]}));
    assert_eq!(cards_in(&wire.take()), 1);
}

#[test]
fn what_an_extension_only_tells_is_told_while_a_stop_is_on() {
    let (mut wire, card) = at_a_command_that_asks();
    stopped_with_a_card_open(&mut wire, 4, &card);
    wire.take();
    wire.pi_says(json!({"type": "extension_ui_request", "id": "n1", "method": "notify", "message": "stopping now", "notifyType": "warning"}));
    wire.pi_says(json!({"type": "extension_ui_request", "id": "t1", "method": "setTitle", "title": "pi - the project"}));
    let updates = wire.updates();
    assert_eq!(kinds_of(&updates), ["notice", "session_info_update"]);
    assert_eq!((updates[0]["level"].as_str(), updates[0]["message"].as_str()), (Some("warning"), Some("stopping now")));
}

#[test]
fn a_question_with_no_id_or_of_a_kind_that_does_not_wait_is_left_as_it_was_while_a_stop_is_on() {
    let (mut wire, card) = at_a_command_that_asks();
    stopped_with_a_card_open(&mut wire, 4, &card);
    wire.take();
    let before = replies(&wire).len();
    // A question that has no id cannot be answered, so none is sent, and it is no card either.
    wire.pi_says(json!({"type": "extension_ui_request", "method": "select", "title": "Pick", "options": ["a"]}));
    // What is not one that waits: a status, a widget, and a kind that nobody knows.
    wire.pi_says(json!({"type": "extension_ui_request", "id": "s1", "method": "setStatus", "statusKey": "k", "statusText": "busy"}));
    wire.pi_says(json!({"type": "extension_ui_request", "id": "w1", "method": "setWidget", "widgetKey": "k", "widgetLines": ["a"]}));
    wire.pi_says(json!({"type": "extension_ui_request", "id": "x1", "method": "somethingNew", "title": "?"}));
    assert!(wire.take().is_empty());
    assert_eq!(replies(&wire).len(), before, "nothing was sent for any of them");
}

#[test]
fn a_stop_before_the_run_begins_gives_the_questions_up_from_the_moment_the_abort_is_sent() {
    let mut wire = Wire::open();
    wire.prompts(3, "go");
    // pi is still taking the prompt in: the Stop is carried out again when the run begins, and a question that the extension asks on the way is given up in both places.
    wire.asks(4, "session/cancel", json!({"sessionId": "s"}));
    wire.take();
    wire.pi_says(json!({"type": "extension_ui_request", "id": "e1", "method": "confirm", "title": "Run it?", "message": "m"}));
    assert_eq!((cards_in(&wire.take()), replies(&wire)), (0, vec![json!({"type": "extension_ui_response", "id": "e1", "cancelled": true})]));
    wire.pi_says(agent_start());
    assert_eq!(wire.commands_of("abort").len(), 2);
    wire.pi_says(json!({"type": "extension_ui_request", "id": "e2", "method": "input", "title": "Name?"}));
    assert_eq!(cards_in(&wire.take()), 0);
    assert_eq!(replies(&wire).len(), 2);
    wire.play(&[agent_end("aborted", None), agent_settled()]);
    assert_eq!(wire.answer(3).and_then(Result::ok), Some(json!({"stopReason": "cancelled"})));
    // The run is settled: the next question is shown.
    wire.pi_says(json!({"type": "extension_ui_request", "id": "e3", "method": "confirm", "title": "Again?", "message": "m"}));
    assert_eq!(cards_in(&wire.take()), 1);
}

#[test]
fn a_stop_that_pi_did_not_take_leaves_the_questions_as_cards() {
    let mut wire = Wire::open();
    wire.pi.refuses.insert("abort".into(), "nothing to abort".into());
    wire.prompts(3, "go");
    wire.pi_says(agent_start());
    wire.asks(4, "session/cancel", json!({"sessionId": "s"}));
    wire.take();
    // pi said that it did not stop: the Stop is not on, and a question is put to the person as before.
    wire.pi_says(json!({"type": "extension_ui_request", "id": "k1", "method": "confirm", "title": "Run it?", "message": "m"}));
    assert_eq!(cards_in(&wire.take()), 1);
    assert!(replies(&wire).is_empty());
}

#[test]
fn a_stop_through_the_engine_with_a_card_open_ends_the_turn_stopped_and_opens_no_second_card() {
    let mut rig = Rig::new(Some("/dialogs"));
    rig.pi.disposition = Some("handled");
    rig.pi.ignores.insert("prompt".into());
    rig.up();
    rig.talk.heard();
    rig.record(json!({"type": "extension_ui_request", "id": "d1", "method": "select", "title": "Pick a colour", "options": ["red", "green"]}));
    let told = rig.talk.heard();
    assert!(ask_of(&told).2.contains("Pick a colour"));
    rig.talk.says(chat::Input::Cancel);
    rig.serve();
    // The command, which `abort` does not end, asks its next question.
    rig.record(json!({"type": "extension_ui_request", "id": "d2", "method": "confirm", "title": "Sure?", "message": "m"}));
    rig.record(json!({"type": "extension_ui_request", "id": "d3", "method": "input", "title": "Your name?"}));
    let told = rig.talk.heard();
    assert!(!told.iter().any(|event| matches!(event, chat::Event::Ask { .. })), "no card opens after the Stop: {told:?}");
    let answered: Vec<String> = rig.commands_of("extension_ui_response").iter().map(|reply| reply["id"].as_str().unwrap_or_default().to_string()).collect();
    assert_eq!(answered, ["d1", "d2", "d3"], "each question was answered once, as given up");
    assert!(rig.commands_of("extension_ui_response").iter().all(|reply| reply["cancelled"] == true));
    // The command ends and pi answers the prompt that began it: the turn is a stop.
    let prompt = rig.commands_of("prompt")[0]["id"].clone();
    rig.record(json!({"type": "response", "command": "prompt", "success": true, "id": prompt, "data": {"disposition": "handled"}}));
    let told = rig.talk.heard();
    assert_eq!(crate::acp::tests::dones(&told).iter().map(|(how, _)| *how).collect::<Vec<_>>(), [chat::How::Stopped], "{told:?}");
}
