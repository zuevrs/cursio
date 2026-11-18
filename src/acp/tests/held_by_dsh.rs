//! dsh's own refusal of a session that another writer has open. dsh holds a session by a lease on a lock file for the whole life of a write handle (no expiry, and it
//! is let go when the process dies), and a second writer is told `session "<id>" is already owned by an active write handle`. None of the phrases that the engine and the
//! window read as a session held by another program was in those words, so a Thread that went back to a worker's session while the superagent had it open was given dsh's
//! raw words, and not the wait and the way out into a copy that every other held session has.

use super::*;

/// What dsh says. The id of a worker's session is its name and thirty-two hex letters.
const DSH_WORDS: &str = "session \"worker-3f9a1c0e5b7d42a8916e0d4c7b2a85f1\" is already owned by an active write handle";

#[test]
fn dshs_refusal_of_a_session_that_a_write_handle_holds_is_a_session_held_by_another_program() {
    // The words may be the message itself or stand behind `Internal error` in its details: `Failure::said` reads both.
    let as_message = Failure { code: -32603, message: DSH_WORDS.to_string(), data: None };
    let as_details = Failure { code: -32603, message: "Internal error".to_string(), data: Some(json!({"details": DSH_WORDS})) };
    for failure in [as_message, as_details] {
        assert!(held_by_another(&failure), "{failure:?}");
    }
    // Words that only name a write handle are no refusal of a held session: a handle that could not be made is another failure.
    let other = Failure { code: -32603, message: "could not open a write handle for the session \"worker-1\"".to_string(), data: None };
    assert!(!held_by_another(&other), "{other:?}");
}

#[test]
fn a_thread_that_goes_back_to_a_session_that_dsh_holds_waits_for_it_as_for_any_held_session() {
    let mut talk = Talk::new(Options { resume: Some("worker-3f9a1c0e5b7d42a8916e0d4c7b2a85f1".into()), ..chatty() });
    up_with(&mut talk, json!({"loadSession": true}));
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "error": {"code": -32603, "message": "Internal error", "data": {"details": DSH_WORDS}}}));
    // Not the end: it is said that it waits, to the window too, and nothing was asked again yet.
    assert_eq!(talk.exit, None);
    let told = talk.heard();
    let waits = told.iter().filter(|event| matches!(event, chat::Event::Note { text, bad: false } if text.contains("waiting for the program"))).count();
    assert_eq!(waits, 1, "{told:?}");
    assert_eq!(talk.sent_methods(), ["initialize", "session/load"]);
    // A moment later the session is asked for again.
    talk.later(HELD_RETRY_AFTER);
    talk.ev(Ev::Tick);
    assert_eq!(talk.sent_methods(), ["initialize", "session/load", "session/load"]);
}

/// The window's side of it: what it shows of a Thread that did not open reads dsh's refusal as a held session too (the way out is a copy of the work).
#[cfg(feature = "gui")]
#[test]
fn the_window_reads_dshs_refusal_as_a_held_session_too() {
    assert!(crate::chat_states::is_held_failure(DSH_WORDS), "the words alone");
    assert!(crate::chat_states::is_held_failure(&format!("no session: Internal error ({DSH_WORDS})")), "as the Thread words a failed load");
    assert!(!crate::chat_states::is_held_failure("no session: Internal error (could not open a write handle for the session)"));
}
