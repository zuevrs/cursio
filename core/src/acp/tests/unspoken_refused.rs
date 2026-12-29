//! A Thread that nobody ever spoke in goes back to a session that its agent has not filed: most agents write a session at the first message, and a server that was restarted has lost the one that an
//! agent of the person's own kept in its memory. The agent says it has no such session, and that is no end of a Thread that has nothing in it: a new session is begun in its place, as it is for a
//! return that the window holds every row of (`return_trip.rs`). A Thread that was spoken in still ends and says so, for what was said in it is in that session. A fake agent stands for it.

use super::custom_instructions::{TEXT, bare_thread_of, begun, blocks_sent, mine, note_of, say};
use super::*;
use crate::config::ChatTools;
use crate::vendors::VendorId;

/// A Thread that goes back to the session `old`, with the Thread's own record saying that `spoken` is so, and an agent that can load sessions: the request that goes back is out.
fn returning(spoken: bool) -> Talk {
    begun(Options { resume: Some("old".into()), unspoken: !spoken, ..bare_thread_of("omp") }, json!({"loadSession": true}), mine)
}

fn refuse_the_last_request(talk: &mut Talk) {
    let refused = last_id(talk);
    talk.hears(json!({"jsonrpc": "2.0", "id": refused, "error": {"code": -32603, "message": "no such session"}}));
}

#[test]
fn a_session_that_the_agent_will_not_open_is_replaced_where_nobody_ever_spoke_in_it_and_the_thread_goes_on() {
    let mut talk = returning(false);
    refuse_the_last_request(&mut talk);
    assert_eq!(talk.exit, None, "the Thread is not at its end");
    assert_eq!(talk.sent_methods(), ["initialize", "session/load", "session/new"]);
    let told = talk.heard();
    assert!(!told.iter().any(|event| matches!(event, chat::Event::Note { bad: true, .. } | chat::Event::Over)), "nothing is said of it: {told:?}");
    let id = last_id(&talk);
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "result": {"sessionId": "fresh-1"}}));
    let told = talk.heard();
    assert!(
        told.iter().any(|event| matches!(event, chat::Event::Hello { ready: true, session: Some(held), .. } if held == "fresh-1")),
        "the window finds out from the session it is told it has: {told:?}"
    );
    // It is a new session, and its first turn is owed what any first turn is.
    say(&mut talk, "hello");
    assert_eq!(blocks_sent(&talk), [[note_of(VendorId::Omp, ChatTools::None, TEXT), "hello".to_string()]]);
    assert_eq!(talk.sent.last().unwrap()["params"]["sessionId"], "fresh-1");
}

#[test]
fn a_session_that_the_agent_will_not_open_still_ends_a_thread_that_was_spoken_in() {
    let mut talk = returning(true);
    refuse_the_last_request(&mut talk);
    assert_eq!(talk.sent_methods(), ["initialize", "session/load"], "no new session in the place of one that has words in it");
    assert!(notes(&talk.heard()).iter().any(|(text, bad)| *bad && text.starts_with("no session:")));
}
