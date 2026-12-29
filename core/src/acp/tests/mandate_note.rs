//! The mandate that a superagent gave a worker is the first words of the worker's Thread, said as one quiet note and not as a message of the person's (b3851). The history of a dsh
//! session marks it (`dsh_history`), the engine tells it as `Event::Mandate`, the Thread keeps its note when the agent comes up (where a note that was told before that goes), and
//! a window that comes late is told it again with the rest.

use super::*;
use crate::testkit::small::log_of;

const BRIEF: &str = "Make the parser accept a trailing comma.";

/// The mandate as the history of a worker's session tells it: a message that carries the mark.
fn mandate(text: &str) -> Value {
    json!({"sessionUpdate": "user_message_chunk", "messageId": "m1", "mandate": true, "content": {"type": "text", "text": text}})
}

/// A worker's session that is gone back to: the mandate, and what the worker answered.
fn gone_back_to(talk: &mut Talk) {
    up_with(talk, json!({"loadSession": true}));
    in_session(talk, "sess-w", mandate(BRIEF));
    in_session(talk, "sess-w", said("On it."));
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {}}));
}

#[test]
fn the_mandate_of_a_session_that_is_loaded_is_told_as_a_note_and_never_as_a_message_of_the_person() {
    let mut talk = Talk::new(Options { resume: Some("sess-w".into()), ..chatty() });
    gone_back_to(&mut talk);
    let told = talk.heard();
    assert!(told.contains(&chat::Event::Mandate { text: BRIEF.into() }), "the mandate is told: {told:?}");
    assert!(!told.iter().any(|event| matches!(event, chat::Event::User { .. })), "it is no message of the person's: {told:?}");
    assert!(told.iter().any(|event| matches!(event, chat::Event::Hello { ready: true, .. })), "the agent is up");
    let log = log_of(told);
    assert_eq!(
        log.items.first(),
        Some(&chat::Item::Note { text: BRIEF.into(), bad: false }),
        "and once the agent is up the Thread still opens with it, quietly: {:?}",
        log.describe()
    );
    assert_eq!(log.items.get(1), Some(&chat::Item::Said("On it.".into())));
    assert_eq!(log.items.iter().filter(|item| matches!(item, chat::Item::User { .. })).count(), 0, "no row of the Thread is a message that the person wrote");
}

#[test]
fn a_window_that_comes_late_is_told_the_mandate_again_with_the_rest_and_the_note_stays() {
    let mut talk = Talk::new(Options { resume: Some("sess-w".into()), ..chatty() });
    gone_back_to(&mut talk);
    talk.heard();
    talk.says(chat::Input::Resend);
    let again = talk.heard();
    assert!(again.contains(&chat::Event::Mandate { text: BRIEF.into() }), "what is kept for a window that comes late has the mandate: {again:?}");
    let log = log_of(again);
    assert_eq!(log.items.first(), Some(&chat::Item::Note { text: BRIEF.into(), bad: false }), "{:?}", log.describe());
    assert_eq!(log.items.iter().filter(|item| matches!(item, chat::Item::Note { .. })).count(), 1, "once, and not once for each time it was told: {:?}", log.describe());
}

#[test]
fn a_mandate_that_is_blank_is_no_note_and_an_ordinary_message_that_is_marked_by_no_one_is_still_a_message() {
    let mut talk = Talk::new(Options { resume: Some("sess-w".into()), ..chatty() });
    up_with(&mut talk, json!({"loadSession": true}));
    in_session(&mut talk, "sess-w", mandate("   "));
    in_session(&mut talk, "sess-w", user_said("m2", "Please run the tests too."));
    in_session(&mut talk, "sess-w", said("Running them."));
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {}}));
    let told = talk.heard();
    assert!(!told.iter().any(|event| matches!(event, chat::Event::Mandate { .. })), "blank words are no mandate: {told:?}");
    assert!(told.contains(&chat::Event::User { text: "Please run the tests too.".into(), queued: false, files: Vec::new() }), "a person's own message is told as it was: {told:?}");
}
