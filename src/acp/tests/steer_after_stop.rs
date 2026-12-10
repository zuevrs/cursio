//! A Stop that is pressed while a message is on its way into the turn.
//!
//! Send now on an agent that takes a message into the turn that runs (Claude Code's `_session/steering`, Codex's `turn/steer`, Droid's second prompt) takes the message out
//! of the queue and asks the agent to take it. If the person presses Stop before the agent has said that it did, what waited in the queue goes back to the field (a Stop is
//! to stop, and not to go on to the next message at once), and so must this message. It did not: the turn ended (by itself, for the agent had not read the cancel, or
//! stopped), the message that the agent never took was put first in the queue, and it began the turn that followed the Stop. Found by the random sequences of
//! `turn_sequences` (claude seeds 449 and 320, codex 449 and 320, droid 159 and 141 of its first run, run again alone there).

use super::steer_claude::{at_work, says_it_steers};
use super::*;

/// Claude Code at work on `first`, with `second` said while it works and then sent into the turn by Send now: the request is out, and nothing has answered it.
fn steer_in_flight() -> Talk {
    let mut talk = at_work(says_it_steers());
    talk.says(chat::Input::Say { text: "second".into(), files: vec![] });
    talk.says(chat::Input::SendNow { at: 0, text: "second".into() });
    assert!(talk.sent.iter().any(|line| line["method"] == "_session/steering"), "the message was sent into the turn: {:?}", talk.sent);
    assert!(talk.engine.queued_words().is_empty(), "and it is no longer one that waits");
    talk.heard();
    talk
}

/// What a Stop that came with a message in the turn left of it: nothing is sent, the Thread is at rest, and the field has the message back once.
fn assert_given_back_to_the_field(talk: &Talk, told: &[chat::Event]) {
    assert_eq!(prompts_sent(talk), ["first"], "nothing was sent after the Stop");
    assert!(talk.engine.is_at_rest(), "the Thread is at rest");
    assert!(talk.engine.queued_words().is_empty(), "no message waits to go next");
    let dropped: Vec<&Vec<String>> = told
        .iter()
        .filter_map(|event| match event {
            chat::Event::QueueDropped { texts, .. } => Some(texts),
            _ => None,
        })
        .collect();
    assert_eq!(dropped, [&vec!["second".to_string()]], "the message is back in the field, once: {told:?}");
}

#[test]
fn a_stop_with_a_message_on_its_way_into_the_turn_does_not_send_it_when_the_turn_ends_by_itself() {
    let mut talk = steer_in_flight();
    talk.says(chat::Input::Cancel);
    // The agent had not read the cancel, and the turn ended as one that went well.
    talk.hears(json!({"jsonrpc": "2.0", "id": 3, "result": {"stopReason": "end_turn"}}));
    let told = talk.heard();
    assert_given_back_to_the_field(&talk, &told);
}

#[test]
fn a_stop_with_a_message_on_its_way_into_the_turn_does_not_send_it_when_the_turn_is_stopped() {
    let mut talk = steer_in_flight();
    talk.says(chat::Input::Cancel);
    talk.hears(json!({"jsonrpc": "2.0", "id": 3, "result": {"stopReason": "cancelled"}}));
    let told = talk.heard();
    assert_given_back_to_the_field(&talk, &told);
}

#[test]
fn a_message_on_its_way_into_the_turn_that_the_agent_did_not_take_and_no_stop_is_pressed_still_goes_next() {
    // The same turn with no Stop: the turn ends by itself, and the message that it did not take is the next in line, as it always was.
    let mut talk = steer_in_flight();
    talk.hears(json!({"jsonrpc": "2.0", "id": 3, "result": {"stopReason": "end_turn"}}));
    assert_eq!(prompts_sent(&talk), ["first", "second"], "the message begins the turn that follows");
}
