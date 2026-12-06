//! What a person is told when dsh will not start or will not take a session back: plain words, with the way on after them, and the engine's own reading of a held session kept in English.

use super::*;
use crate::io_words::with_next;

fn failure(message: &str) -> Failure {
    Failure { code: -32000, message: message.to_string(), data: None }
}

#[test]
fn what_the_server_refused_is_read_by_the_words_it_used() {
    let table = [
        ("session \"s1\" is already owned by an active write handle", Refusal::Occupied),
        ("the session is occupied", Refusal::Occupied),
        ("session s1 is in use by another process", Refusal::Occupied),
        ("session s1 not found", Refusal::Missing),
        ("no such session: s1", Refusal::Missing),
        ("the session does not exist", Refusal::Missing),
        ("the log of s1 is unreadable", Refusal::Unreadable),
        ("the log was written by an incompatible version", Refusal::Unreadable),
        ("something nobody expected", Refusal::Other),
        ("", Refusal::Other),
    ];
    for (said, kind) in table {
        assert_eq!(refusal_of(&failure(said)), kind, "{said:?}");
    }
}

#[test]
fn a_session_that_would_not_come_back_is_told_in_plain_words_with_the_way_on() {
    let table = [
        ("session \"s1\" is already owned by an active write handle", "This session is open in another dsh. Close it there, or wait for it to end, and send your message again"),
        ("session s1 not found", "dsh has no record of this session any more. Start a new Thread to go on"),
        ("the log of s1 is unreadable", "dsh could not read the history of this session. Start a new Thread to go on"),
        ("something nobody expected\nand a second line", "dsh could not take the session back: something nobody expected. Send your message again to try once more"),
    ];
    for (said, words) in table {
        let told = resume_failed_words(&failure(said));
        assert_eq!(told, words, "{said:?}");
        assert!(!told.ends_with('.'), "a note of the window has no full stop at its end: {told}");
        assert_eq!(told.matches(". ").count(), 1, "the sentence and its way on, each of its own: {told}");
        assert!(!told.contains("-32000") && !told.contains("JSON") && !told.contains("write handle"), "the wire's words are not the person's: {told}");
    }
    assert_eq!(with_next("a", "b"), "a. b", "the words are the ones that `with_next` makes");
}

#[test]
fn a_start_that_was_refused_says_how_to_go_on_the_usual_way() {
    let told = start_failed_words(&failure("unknown profile `sdk`\nthe rest"));
    assert_eq!(told, "dsh could not start over its SDK: unknown profile `sdk`. To use dsh the usual way again, set dsh = \"acp\" under [agent_route] in the settings file");
    assert!(!told.ends_with('.'));
}

#[test]
fn a_server_that_will_not_start_refuses_the_session_the_engine_asked_for_in_those_words_and_goes_quiet() {
    let server = Server::new().answer("initialize", Reply::Failure(-32000, "unknown profile `sdk`"));
    let mut rig = Rig::new(server);
    rig.engine(&initialize_request(1));
    rig.engine(&new_session_request(2, FOLDER));
    let words = start_failed_words(&failure("unknown profile `sdk`"));
    assert_eq!(rig.response_to(2), Some(Err(words)));
    let heard = rig.server.heard.len();
    rig.engine(&prompt_request(3, "anything", "hello"));
    assert_eq!(rig.server.heard.len(), heard, "nothing more is said to a server that would not start");
    assert!(rig.close().server.methods().iter().all(|method| method != "shutdown"));
}

#[test]
fn a_session_the_engine_asked_to_take_back_that_another_dsh_holds_is_given_back_in_the_words_the_engine_waits_on() {
    for said in ["session \"s1\" is already owned by an active write handle", "the session is occupied", "session s1 is in use by another process"] {
        let server = Server::new().answer("session/resume", Reply::Failure(-32000, said));
        let mut rig = Rig::new(server);
        rig.engine(&initialize_request(1));
        rig.engine(&resume_request(2, "s1", FOLDER));
        let Some(Err(message)) = rig.response_to(2) else { panic!("{said}: the engine is refused: {:?}", rig.told) };
        let lower = message.to_lowercase();
        assert!(HELD_SESSION_PHRASES.iter().any(|phrase| lower.contains(phrase)), "{said}: the engine reads a held session by its words, and these are English whatever the window says: {message}");
        assert_eq!(rig.server.methods(), ["initialize", "session/resume"]);
    }
}

#[test]
fn a_session_that_is_gone_is_given_back_with_the_servers_own_words() {
    let server = Server::new().answer("session/resume", Reply::Failure(-32000, "session s1 not found"));
    let mut rig = Rig::new(server);
    rig.engine(&initialize_request(1));
    rig.engine(&resume_request(2, "s1", FOLDER));
    assert_eq!(rig.response_to(2), Some(Err("session s1 not found".to_string())), "the engine has its own words for a session that is gone, and reads these");
    // And the engine's next message asks the server again, since nothing says the session cannot come back.
    rig.engine(&prompt_request(3, "s1", "hello"));
    assert_eq!(rig.server.methods(), ["initialize", "session/resume", "session/resume", "session/prompt"]);
}
