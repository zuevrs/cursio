//! What the server, or the program that carries it, may say that is not what was meant: a line that is no JSON, a line cut in the middle, a method that is not known, an event of a kind that is not
//! known, an answer to a request that nobody made, two decisions asked at once, and a question that the server stops waiting for while its card is open. None of them ends the Thread, and none
//! changes what the next good line comes to.

use super::*;

/// A rig with a turn that runs (the prompt of id 3).
fn running() -> (Rig, String) {
    let (mut rig, session) = open_rig(Server::new());
    rig.engine(&prompt_request(3, &session, "do it"));
    rig.forget();
    (rig, session)
}

/// What a good line comes to after the hostile ones: the turn that runs ends well.
fn still_works(rig: &mut Rig, session: &str) {
    rig.server_says(&assistant_says(session, "ok", "still here"));
    rig.server_says(&turn_end(session, "completed"));
    assert_eq!(rig.response_to(3), Some(Ok(json!({"stopReason": "end_turn"}))), "{:?}", rig.told);
    assert_eq!(rig.updates_of("agent_message_chunk").last().map(|update| update["content"]["text"].clone()), Some(json!("still here")));
}

#[test]
fn a_line_that_is_no_json_says_nothing_and_changes_nothing() {
    let (mut rig, session) = running();
    for line in ["", "   ", "not json at all", "{", "[1, 2, 3]", "42", "null", "\"a string\"", "<html>502</html>", "\u{feff}", "{\"jsonrpc\": \"2.0\"}", "{\"method\": 5}"] {
        let (to_server, to_engine) = rig.bridge.hear_server(line);
        assert!(to_server.is_empty() && to_engine.is_empty(), "{line:?} came to {to_server:?} and {to_engine:?}");
    }
    still_works(&mut rig, &session);
}

#[test]
fn a_line_cut_in_the_middle_is_no_event_and_the_whole_one_after_it_is() {
    let (mut rig, session) = running();
    let whole = assistant_says(&session, "a1", "the whole words");
    for at in [1, 10, whole.len() / 2, whole.len() - 1] {
        let cut = &whole[..at];
        let (to_server, to_engine) = rig.bridge.hear_server(cut);
        assert!(to_server.is_empty() && to_engine.is_empty(), "a line cut at {at} came to something: {to_engine:?}");
    }
    assert!(rig.told.is_empty());
    rig.server_says(&whole);
    assert_eq!(rig.updates_of("agent_message_chunk").len(), 1, "the line that is whole is told once");
    rig.server_says(&turn_end(&session, "completed"));
    assert_eq!(rig.response_to(3), Some(Ok(json!({"stopReason": "end_turn"}))));
}

#[test]
fn a_request_of_a_method_the_client_has_no_handler_for_is_refused_and_a_notice_of_one_is_left_alone() {
    let (mut rig, session) = running();
    rig.server_says(&server_request(json!(41), "client/never-heard-of", json!({"a": 1})));
    let refusals = rig.server.answers_heard();
    assert_eq!(refusals.len(), 1, "the server that waits for an answer is given one: {refusals:?}");
    assert_eq!(refusals[0]["id"], json!(41));
    assert_eq!(refusals[0]["error"]["code"], json!(-32601), "the code of a method that is not handled");
    rig.server_says(&server_notice("server/never-heard-of", json!({"sessionId": session})));
    assert_eq!(rig.server.answers_heard().len(), 1, "a notice has no one waiting for an answer");
    assert!(rig.told.is_empty(), "{:?}", rig.told);
    still_works(&mut rig, &session);
}

#[test]
fn an_answer_with_an_id_that_nobody_asked_is_left_alone_whatever_the_id_is() {
    let (mut rig, session) = running();
    let before = rig.server.heard.len();
    for id in [json!(9999), json!(0), json!(-1), json!("x"), json!("dsh-ask-1"), json!(null), json!(1.5), json!([1])] {
        for body in [json!({"result": {}}), json!({"error": {"code": -1, "message": "no"}}), json!({"result": {"messageId": "m77"}})] {
            let mut frame = json!({"jsonrpc": "2.0", "id": id});
            frame.as_object_mut().unwrap().extend(body.as_object().unwrap().clone());
            let (to_server, to_engine) = rig.bridge.hear_server(&frame.to_string());
            assert!(to_server.is_empty() && to_engine.is_empty(), "{frame} came to {to_server:?} and {to_engine:?}");
        }
    }
    assert_eq!(rig.server.heard.len(), before);
    // The engine's own answers to ids that the bridge never asked it are left alone as well.
    let (to_server, to_engine) = rig.bridge.hear_engine(&json!({"jsonrpc": "2.0", "id": "dsh-ask-77", "result": {"outcome": {"outcome": "selected", "optionId": "allow"}}}).to_string());
    assert!(to_server.is_empty() && to_engine.is_empty(), "an answer to a card that was never shown grants nothing: {to_server:?}");
    let (to_server, _) = rig.bridge.hear_engine(&json!({"jsonrpc": "2.0", "id": 12345, "result": {}}).to_string());
    assert!(to_server.is_empty());
    still_works(&mut rig, &session);
}

#[test]
fn a_receipt_that_comes_twice_or_for_a_message_that_is_gone_changes_nothing() {
    let (mut rig, session) = running();
    // The request that the receipt answers is the bridge's second (the first is `initialize`).
    let receipt = json!({"jsonrpc": "2.0", "id": 2, "result": {"messageId": "m1"}}).to_string();
    rig.server_says(&receipt);
    rig.server_says(&receipt);
    assert!(rig.told.is_empty(), "{:?}", rig.told);
    still_works(&mut rig, &session);
}

#[test]
fn two_decisions_asked_at_once_are_two_cards_each_answered_once_by_its_own_id() {
    let (mut rig, session) = running();
    rig.server_says(&server_request(json!(100), "approval/request", json!({"toolName": "bash", "callId": "c1", "reason": "run the build"})));
    rig.server_says(&server_request(json!("req-b"), "approval/request", json!({"toolName": "write", "callId": "c2"})));
    let cards = rig.asked_of_engine();
    assert_eq!(cards.len(), 2, "{cards:?}");
    assert!(cards.iter().all(|(_, method, _)| method == "session/request_permission"));
    assert_ne!(cards[0].0, cards[1].0, "each card has an id of its own");
    // The second is answered first, with a rejection; the server hears one answer, for its own id.
    let answer = |id: &Value, option: &str| json!({"jsonrpc": "2.0", "id": id, "result": {"outcome": {"outcome": "selected", "optionId": option}}}).to_string();
    rig.engine(&answer(&cards[1].0, "reject"));
    let heard = rig.server.answers_heard();
    assert_eq!(heard.len(), 1, "{heard:?}");
    assert_eq!((heard[0]["id"].clone(), heard[0]["result"]["outcome"].clone()), (json!("req-b"), json!("rejected")));
    // The same card answered again says nothing more: nothing is granted twice.
    rig.engine(&answer(&cards[1].0, "allow"));
    assert_eq!(rig.server.answers_heard().len(), 1);
    rig.engine(&answer(&cards[0].0, "allow"));
    let heard = rig.server.answers_heard();
    assert_eq!(heard.len(), 2);
    assert_eq!((heard[1]["id"].clone(), heard[1]["result"]["outcome"].clone()), (json!(100), json!("allowed-once")));
    still_works(&mut rig, &session);
}

#[test]
fn a_question_that_the_server_stops_waiting_for_is_taken_back_from_the_thread_and_its_late_answer_is_dropped() {
    let (mut rig, session) = running();
    let ask = json!({"requestId": "rq-1", "questions": [{"id": "which", "question": "Which one?", "options": [{"label": "A"}, {"label": "B"}]}]});
    rig.server_says(&server_request(json!(7), "user-question/ask", ask));
    let cards = rig.asked_of_engine();
    assert_eq!(cards.len(), 1);
    assert_eq!(cards[0].1, "elicitation/create");
    rig.server_says(&server_notice("user-question.cancelled", json!({"requestId": "rq-1"})));
    let taken = rig.notices_of("$/cancel_request");
    assert_eq!(taken, [json!({"requestId": cards[0].0})], "the card of the question is taken away from the Thread");
    let late = json!({"jsonrpc": "2.0", "id": cards[0].0, "result": {"action": "accept", "content": {"q0": "A"}}}).to_string();
    rig.engine(&late);
    assert!(rig.server.answers_heard().is_empty(), "the server stopped waiting: a late answer is not sent: {:?}", rig.server.answers_heard());
    // A cancellation of a question that is not open (or that has no id) says nothing either.
    rig.server_says(&server_notice("user-question.cancelled", json!({"requestId": "rq-unknown"})));
    rig.server_says(&server_notice("user-question.cancelled", json!({})));
    assert_eq!(rig.notices_of("$/cancel_request").len(), 1);
    still_works(&mut rig, &session);
}

#[test]
fn a_decision_asked_with_nothing_in_it_is_still_a_card_and_a_question_with_nothing_to_ask_is_dismissed() {
    let (mut rig, session) = running();
    rig.server_says(&server_request(json!(1), "approval/request", json!({})));
    let cards = rig.asked_of_engine();
    assert_eq!(cards.len(), 1, "a decision that names nothing is still the person's to give");
    rig.server_says(&server_request(json!(2), "user-question/ask", json!({"questions": []})));
    rig.server_says(&server_request(json!(3), "user-question/ask", json!({"questions": [{"question": "   "}]})));
    rig.server_says(&server_request(json!(4), "user-question/ask", json!({})));
    let dismissed = rig.server.answers_heard();
    assert_eq!(dismissed.len(), 3, "{dismissed:?}");
    for (answer, id) in dismissed.iter().zip([2, 3, 4]) {
        assert_eq!((answer["id"].clone(), answer["result"].clone()), (json!(id), json!({"cancelled": true})), "nothing to ask is a dismissal, never an answer");
    }
    assert_eq!(rig.asked_of_engine().len(), 1, "no card was made for them");
    still_works(&mut rig, &session);
}

#[test]
fn a_request_for_a_decision_with_no_session_open_is_refused_and_asks_nobody() {
    let mut rig = Rig::new(Server::new());
    rig.engine(&initialize_request(1));
    rig.server_says(&server_request(json!(5), "approval/request", json!({"toolName": "bash"})));
    assert!(rig.asked_of_engine().is_empty(), "there is no Thread to put the card in");
    let refusals = rig.server.answers_heard();
    assert_eq!(refusals.len(), 1);
    assert!(refusals[0].get("error").is_some(), "{refusals:?}");
}

#[test]
fn a_message_with_nothing_the_server_takes_is_refused_and_one_that_is_too_much_waits_no_longer() {
    let (mut rig, session) = open_rig(Server::new());
    rig.engine(&engine_request(3, "session/prompt", json!({"sessionId": session, "prompt": []})));
    assert!(matches!(rig.response_to(3), Some(Err(_))), "{:?}", rig.told);
    assert!(rig.server.params_of("session/prompt").is_empty(), "nothing was sent for it");
    rig.engine(&engine_request(4, "session/prompt", json!({"sessionId": session, "prompt": "words, not blocks"})));
    assert!(matches!(rig.response_to(4), Some(Err(_))));
    // A server that never opens does not fill the memory: past the most a message that waits is refused.
    let mut waiting = Rig::new(Server::new().answer("initialize", Reply::Silence));
    waiting.engine(&initialize_request(1));
    waiting.engine(&resume_request(2, "s-1", FOLDER));
    for id in 10..(10 + MOST_HELD as u64 + 5) {
        waiting.engine(&prompt_request(id, "s-1", "wait"));
    }
    let refused = waiting.responses().into_iter().filter(|(_, result)| result.is_err()).count();
    assert_eq!(refused, 5, "the five past the most are refused");
}

#[test]
fn a_flood_of_lines_that_mean_nothing_leaves_the_bridge_as_it_was() {
    let (mut rig, session) = running();
    for n in 0..500 {
        rig.server_says(&server_notice(&format!("server/noise-{n}"), json!({"n": n})));
        rig.server_says(&event(&session, &format!("plugin:noise/{n}"), json!({"n": n})));
        rig.server_says(&format!("garbage {n}"));
    }
    assert!(rig.told.is_empty());
    assert!(rig.server.answers_heard().is_empty());
    still_works(&mut rig, &session);
}
