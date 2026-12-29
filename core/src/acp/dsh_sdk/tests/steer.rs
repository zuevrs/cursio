//! A message into a turn that runs: the server queues a second `session/prompt` at once and the turn reads it at its next step, so the bridge sends it as it comes, keeps what the engine waits for until the
//! turn that read it is over, and says when a turn ended before it could be read. And what the card says of it.

use super::*;
use crate::vendors::{AgentRoute, SendNow, VendorId};

/// The words of each message that was sent to the server, in order.
fn sent_words(rig: &Rig) -> Vec<String> {
    rig.server.params_of("session/prompt").iter().map(|params| params["contentBlocks"][0]["text"].as_str().unwrap_or_default().to_string()).collect()
}

/// The ids of the engine's prompts that have been answered, in the order they were (the ids below 3 are `initialize` and `session/new`).
fn answered(rig: &Rig) -> Vec<u64> {
    rig.responses().iter().filter_map(|(id, _)| id.as_u64()).filter(|id| *id >= 3).collect()
}

/// A turn that runs with the prompt of id 3 and two more said into it (ids 4 and 5).
fn three_said() -> (Rig, String) {
    let (mut rig, session) = open_rig(Server::new());
    rig.engine(&prompt_request(3, &session, "first"));
    rig.engine(&prompt_request(4, &session, "second"));
    rig.engine(&prompt_request(5, &session, "third"));
    rig.forget();
    (rig, session)
}

#[test]
fn a_message_into_a_running_turn_goes_to_the_server_at_once_in_the_order_it_was_said_and_once() {
    let (mut rig, session) = open_rig(Server::new());
    rig.engine(&prompt_request(3, &session, "first"));
    assert_eq!(sent_words(&rig), ["first"]);
    rig.engine(&prompt_request(4, &session, "second"));
    assert_eq!(sent_words(&rig), ["first", "second"], "it goes while the first turn runs, and nothing waits for its end");
    rig.engine(&prompt_request(5, &session, "third"));
    assert_eq!(sent_words(&rig), ["first", "second", "third"]);
    let ids: Vec<u64> = rig.server.heard.iter().filter(|frame| frame["method"] == "session/prompt").filter_map(|frame| frame["id"].as_u64()).collect();
    assert_eq!(ids.len(), 3);
    assert!(ids.windows(2).all(|pair| pair[0] < pair[1]), "each is a request of its own: {ids:?}");
    assert!(!rig.server.methods().contains(&"session/cancel".to_string()), "nothing is cancelled to put a message into the turn");
    assert!(answered(&rig).is_empty(), "no prompt is answered by being sent: {:?}", rig.told);
}

#[test]
fn a_message_that_a_step_read_is_told_as_taken_into_the_turn_and_is_answered_with_it_in_order() {
    let (mut rig, session) = three_said();
    rig.server_says(&user_message(&session, "m1", "first"));
    assert!(rig.updates_of("notice").is_empty(), "the message that began the turn is no message into it");
    rig.server_says(&user_message(&session, "m2", "second"));
    let notes = rig.updates_of("notice");
    assert_eq!(notes.len(), 1, "{notes:?}");
    assert_eq!(notes[0]["message"], json!("dsh took your message into the turn that was running"));
    rig.server_says(&user_message(&session, "m3", "third"));
    assert_eq!(rig.updates_of("notice").len(), 2, "one note for each message that went into the turn");
    rig.server_says(&turn_end(&session, "completed"));
    assert_eq!(answered(&rig), [3, 4, 5], "the turn's own prompt first, and then the messages in the order they were said, each once");
    assert!(rig.responses().iter().all(|(_, result)| *result == Ok(json!({"stopReason": "end_turn"}))), "{:?}", rig.responses());
    assert!(rig.bridge.prompts.is_empty());
}

#[test]
fn a_message_the_turn_ended_before_reading_stays_for_the_next_turn_and_is_answered_there_once() {
    let (mut rig, session) = three_said();
    rig.server_says(&user_message(&session, "m1", "first"));
    rig.server_says(&user_message(&session, "m2", "second"));
    rig.server_says(&turn_end(&session, "completed"));
    assert_eq!(answered(&rig), [3, 4], "the third was not read: it is not answered");
    let kept: Vec<String> = rig.updates_of("notice").iter().filter_map(|note| note["message"].as_str().map(str::to_string)).collect();
    assert!(kept.iter().any(|note| note == "dsh keeps your message for its next turn: the turn ended before it could be read"), "{kept:?}");
    assert_eq!(rig.bridge.prompts.len(), 1);
    // The server runs the message it kept as the turn that comes next: that turn reads it and ends, and the answer is the message's.
    rig.forget();
    rig.server_says(&user_message(&session, "m3", "third"));
    assert!(rig.updates_of("notice").is_empty(), "it is a turn of its own now, and no message into one");
    rig.server_says(&turn_end(&session, "completed"));
    assert_eq!(answered(&rig), [5], "answered once, by the turn that read it");
    rig.server_says(&turn_end(&session, "completed"));
    assert_eq!(answered(&rig), [5], "a turn that ends with nothing waiting answers nothing");
}

#[test]
fn a_turn_that_failed_before_it_read_its_own_message_says_so_and_the_message_is_not_lost() {
    let (mut rig, session) = open_rig(Server::new());
    rig.engine(&prompt_request(3, &session, "first"));
    rig.forget();
    rig.server_says(&event(&session, "turn/end", json!({"reason": {"kind": "error", "error": {"message": "the model could not be reached"}}})));
    assert_eq!(rig.response_to(3), Some(Err("the model could not be reached".to_string())));
    let notes: Vec<String> = rig.updates_of("notice").iter().filter_map(|note| note["message"].as_str().map(str::to_string)).collect();
    assert_eq!(notes, ["dsh did not read your message before the turn failed, and keeps it for the next turn"]);
    // One that the turn read before it failed has no such note.
    let (mut rig, session) = open_rig(Server::new());
    rig.engine(&prompt_request(3, &session, "first"));
    rig.server_says(&user_message(&session, "m1", "first"));
    rig.forget();
    rig.server_says(&event(&session, "turn/end", json!({"reason": {"kind": "error", "error": {"message": "boom"}}})));
    assert!(rig.updates_of("notice").is_empty(), "{:?}", rig.updates());
}

#[test]
fn a_message_read_before_its_receipt_came_is_known_by_its_words() {
    let server = Server::new().answer("session/prompt", Reply::Silence).answer("session/prompt", Reply::Silence);
    let (mut rig, session) = open_rig(server);
    rig.engine(&prompt_request(3, &session, "first"));
    rig.engine(&prompt_request(4, &session, "second words"));
    rig.forget();
    // The stream says what was read with no id that the bridge has seen: the words tell which message it is.
    rig.server_says(&event(&session, "user/message", json!({"message": {"content": [{"type": "text", "text": "first"}], "source": {"kind": "user"}}})));
    rig.server_says(&event(&session, "user/message", json!({"message": {"content": [{"type": "text", "text": "second words\nand a second line"}], "source": {"kind": "user"}}})));
    assert_eq!(rig.updates_of("notice").len(), 1, "the second was read into the turn");
    rig.server_says(&turn_end(&session, "completed"));
    assert_eq!(answered(&rig), [3, 4]);
}

#[test]
fn what_the_program_puts_into_a_step_is_not_a_message_of_the_person_s() {
    let (mut rig, session) = open_rig(Server::new());
    rig.engine(&prompt_request(3, &session, "first"));
    rig.forget();
    for kind in ["file-notice", "skill", "system-reminder", "goal"] {
        rig.server_says(&event(&session, "user/message", json!({"id": "ctx", "message": {"content": "context", "source": {"kind": kind}}})));
    }
    assert!(rig.bridge.prompts.front().is_some_and(|prompt| !prompt.read), "a context that the program put in did not read the person's message");
    rig.server_says(&user_message(&session, "m1", "first"));
    assert!(rig.bridge.prompts.front().is_some_and(|prompt| prompt.read));
}

#[test]
fn a_message_the_server_would_not_take_is_answered_with_its_refusal_and_is_no_longer_waited_for() {
    let server = Server::new().answer("session/prompt", Reply::Silence).answer("session/prompt", Reply::Failure(-32000, "the queue is full"));
    let (mut rig, session) = open_rig(server);
    rig.engine(&prompt_request(3, &session, "first"));
    rig.engine(&prompt_request(4, &session, "second"));
    assert_eq!(rig.response_to(4), Some(Err("the queue is full".to_string())), "the engine gives the message back (`fail_pending_steer`) when the prompt that was sent into the turn fails");
    assert_eq!(rig.bridge.prompts.len(), 1, "the turn's own prompt still waits for its end");
    rig.server_says(&turn_end(&session, "completed"));
    assert_eq!(answered(&rig), [4, 3]);
}

#[test]
fn a_picture_the_server_cannot_take_is_said_and_not_dropped_in_silence() {
    let (mut rig, session) = open_rig(Server::new());
    let prompt = json!({"sessionId": session, "prompt": [{"type": "text", "text": "look"}, {"type": "image", "mimeType": "image/bmp", "data": "AAAA"}, {"type": "image", "mimeType": "image/png", "data": "iVBORw0KGgo="}]});
    rig.engine(&engine_request(3, "session/prompt", prompt));
    let blocks = rig.server.params_of("session/prompt")[0]["contentBlocks"].as_array().cloned().unwrap();
    assert_eq!(blocks.len(), 2, "the words and the picture of a kind that the server takes: {blocks:?}");
    let notes: Vec<String> = rig.updates_of("notice").iter().filter_map(|note| note["message"].as_str().map(str::to_string)).collect();
    assert_eq!(notes, ["1 part of your message was not sent: dsh over its SDK takes text and pictures only"]);
}

#[test]
fn the_card_takes_the_message_into_the_turn_on_the_sdk_route_and_only_on_it() {
    let card = VendorId::Dsh.spec();
    assert_eq!(card.send_now_on(AgentRoute::Sdk), SendNow::IntoTurn);
    assert_eq!(card.send_now_on(AgentRoute::Acp), SendNow::StopsAndSends, "on ACP dsh stops the turn and sends the message, as it always did");
    assert_eq!(card.send_now(), SendNow::StopsAndSends, "the route that nothing chose is ACP");
    assert!(!crate::vendors::steers_in_turn("dsh"), "the queue's tip is the default route's until a Thread of the other is known");
    assert_eq!(SendNow::IntoTurn.words(), "takes the message into the turn", "the words of the card, which the doctor and the sent line say");
    // The flag that the card reads is in the answer that the bridge gives to `initialize`.
    let flag = card.acp_quirks.prompt_in_turn_flag().expect("the card names the flag for the route that has the bridge");
    assert_eq!(flag, PROMPT_WHILE_RUNNING);
    assert_eq!(initialized().pointer(flag), Some(&json!(true)));
    // No other card moves with the route.
    for &other in crate::vendors::all() {
        if other != VendorId::Dsh {
            let spec = other.spec();
            assert_eq!(spec.send_now_on(AgentRoute::Sdk), spec.send_now_on(AgentRoute::Acp), "{}", spec.key);
        }
    }
}
