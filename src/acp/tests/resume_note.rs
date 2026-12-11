//! The note of the first turn (the briefing and the person's own instructions) for a session that was gone back to (b5880). A session that its load tells no message of the person in was made and
//! never spoken to (the Thread was closed before its first message and came back when the app was started again), so it never had the note: it goes with the first words that the person says in
//! it. A session whose load tells a message of the person has had its first turn (`custom_instructions`), one that is only gone on from (`session/resume`) tells nothing of what was said and has
//! had its turns, and a fork is of a session that has. A stand-in agent says what a real one says; no test here starts a real agent.

use super::custom_instructions::{bare_thread_of, begun, blocks_sent, finish, mine, note_of, say, TEXT};
use super::*;
use crate::config::ChatTools;
use crate::vendors::VendorId;

/// A Thread of omp that goes back to the session `old` by a load, with the load asked and not yet answered.
fn going_back_by_load() -> Talk {
    let capabilities = json!({"loadSession": true, "sessionCapabilities": {"resume": {}}});
    let talk = begun(Options { resume: Some("old".into()), ..bare_thread_of("omp") }, capabilities, mine);
    assert_eq!(talk.sent_methods().last().map(String::as_str), Some("session/load"), "{:?}", talk.sent_methods());
    talk
}

fn answers_the_last_request(talk: &mut Talk) {
    let id = last_id(talk);
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "result": {}}));
}

#[test]
fn a_session_that_its_load_tells_no_message_of_the_person_in_gets_the_note_with_the_first_words() {
    let mut talk = going_back_by_load();
    // What an agent may tell of a session that was never spoken to: a line of its own, and no message of the person's.
    in_session(&mut talk, "old", said("Ready when you are."));
    answers_the_last_request(&mut talk);
    say(&mut talk, "carry on");
    assert_eq!(blocks_sent(&talk), [[note_of(VendorId::Omp, ChatTools::None, TEXT), "carry on".to_string()]], "{:?}", talk.sent_methods());
    // The note is said once: the turn after it has none.
    finish(&mut talk);
    say(&mut talk, "and then");
    assert_eq!(blocks_sent(&talk)[1], ["and then"]);
}

#[test]
fn a_session_that_its_load_tells_nothing_at_all_in_gets_the_note_too() {
    let mut talk = going_back_by_load();
    answers_the_last_request(&mut talk);
    say(&mut talk, "carry on");
    assert_eq!(blocks_sent(&talk), [[note_of(VendorId::Omp, ChatTools::None, TEXT), "carry on".to_string()]], "{:?}", talk.sent_methods());
}

#[test]
fn a_session_that_its_load_tells_a_message_of_the_person_in_is_not_told_again() {
    let mut talk = going_back_by_load();
    in_session(&mut talk, "old", user_said("m1", "fix the parser"));
    in_session(&mut talk, "old", said("Done."));
    answers_the_last_request(&mut talk);
    say(&mut talk, "carry on");
    assert_eq!(blocks_sent(&talk), [["carry on"]], "the session has had its first turn: {:?}", talk.sent_methods());
}

#[test]
fn a_session_that_is_only_gone_on_from_tells_nothing_of_what_was_said_and_is_not_told_again() {
    // An agent that can go on from a session and cannot load it: the session has had its turns and none of them is told.
    let capabilities = json!({"sessionCapabilities": {"resume": {}}});
    let mut talk = begun(Options { resume: Some("old".into()), ..bare_thread_of("omp") }, capabilities, mine);
    assert_eq!(talk.sent_methods().last().map(String::as_str), Some("session/resume"), "{:?}", talk.sent_methods());
    answers_the_last_request(&mut talk);
    say(&mut talk, "carry on");
    assert_eq!(blocks_sent(&talk), [["carry on"]], "{:?}", talk.sent_methods());
}

#[test]
fn a_session_that_is_only_gone_on_from_gets_the_note_when_the_threads_own_record_says_nobody_spoke_in_it() {
    // The same agent that tells nothing of what was said (`session/resume`), but the Thread was closed before its first message and its own record says so (`--unspoken`).
    let capabilities = json!({"sessionCapabilities": {"resume": {}}});
    let mut talk = begun(Options { resume: Some("old".into()), unspoken: true, ..bare_thread_of("omp") }, capabilities, mine);
    assert_eq!(talk.sent_methods().last().map(String::as_str), Some("session/resume"), "{:?}", talk.sent_methods());
    answers_the_last_request(&mut talk);
    say(&mut talk, "carry on");
    assert_eq!(blocks_sent(&talk), [[note_of(VendorId::Omp, ChatTools::None, TEXT), "carry on".to_string()]], "{:?}", talk.sent_methods());
    // The note is said once: the turn after it has none.
    finish(&mut talk);
    say(&mut talk, "and then");
    assert_eq!(blocks_sent(&talk)[1], ["and then"]);
}

#[test]
fn a_message_of_the_person_that_the_agent_tells_outweighs_the_record_that_nobody_spoke() {
    let capabilities = json!({"loadSession": true, "sessionCapabilities": {"resume": {}}});
    let mut talk = begun(Options { resume: Some("old".into()), unspoken: true, ..bare_thread_of("omp") }, capabilities, mine);
    in_session(&mut talk, "old", user_said("m1", "fix the parser"));
    in_session(&mut talk, "old", said("Done."));
    answers_the_last_request(&mut talk);
    say(&mut talk, "carry on");
    assert_eq!(blocks_sent(&talk), [["carry on"]], "the agent says that the session had its first turn: {:?}", talk.sent_methods());
}
