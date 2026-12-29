//! A Thread whose agent is begun again says what it can do anew (`engine/session.rs`, `initialized`): the program that comes answers `initialize` for itself, and the window is told that answer and
//! none of the one before it. A program that says another way back to the session than the one before it did (`session/resume` where it said `session/load`, or the reverse) is asked by that way. One that
//! says none is not given a new session in the place of the conversation, which would lose it, in an access that nobody judged (`engine/scope.rs`); the Thread says so, and keeps what waits. The
//! agent is a stand-in whose first start and whose start after the wake say what each case needs; no agent runs.

use super::asleep::{claude, waiting_thread};
use super::dialect_helpers::say;
use super::*;

/// What a program that is begun again says of itself and of what it can do: `capabilities`.
fn says_itself(talk: &mut Talk, capabilities: Value) {
    talk.hears(json!({"jsonrpc": "2.0", "id": last_id(talk), "result": {
        "protocolVersion": 1,
        "agentInfo": {"name": "fake", "title": "Fake Agent", "version": "1.2"},
        "agentCapabilities": capabilities,
        "authMethods": [],
    }}));
}

/// A Thread of Claude Code that was started saying `first`, has had one turn, is let go of, and is woken by the next message: its program is begun again and has not answered yet.
fn begun_again(first: Value) -> Talk {
    let mut talk = waiting_thread(claude(), first);
    talk.heard();
    talk.says(chat::Input::Sleep);
    assert_eq!(talk.sleeps, 1, "the agent is let go of");
    say(&mut talk, "again");
    assert_eq!(talk.wakes, ["s1"], "and begun again for the session that the Thread has");
    assert_eq!(talk.sent.last().map(|sent| sent["method"].as_str()), Some(Some("initialize")), "nothing else is asked before the program has said who it is");
    talk.heard();
    talk
}

#[test]
fn an_agent_begun_again_is_asked_for_its_session_by_the_way_that_it_says_now() {
    let loads = || json!({"loadSession": true});
    let resumes = || json!({"sessionCapabilities": {"resume": {}}});
    for (first, now, method) in [(loads(), resumes(), "session/resume"), (resumes(), loads(), "session/load")] {
        let mut talk = begun_again(first);
        says_itself(&mut talk, now);
        let asked = talk.sent.last().expect("something was asked").clone();
        assert_eq!((asked["method"].as_str(), asked["params"]["sessionId"].as_str()), (Some(method), Some("s1")), "{asked}");
        // It is the session that the Thread had, and the message that waited goes once it is up.
        talk.hears(json!({"jsonrpc": "2.0", "id": asked["id"], "result": {}}));
        assert_eq!(prompts_sent(&talk), ["hi", "again"], "{method}: {:?}", talk.sent_methods());
    }
}

#[test]
fn an_agent_begun_again_that_can_no_longer_go_back_to_the_session_is_not_given_a_new_one() {
    let mut talk = begun_again(json!({"loadSession": true}));
    let before = talk.sent.len();
    says_itself(&mut talk, json!({}));
    let asked: Vec<&str> = talk.sent[before..].iter().filter_map(|sent| sent["method"].as_str()).collect();
    assert!(asked.is_empty(), "no session of any kind is asked for: {asked:?}");
    let told = talk.heard();
    assert!(told.iter().any(|event| matches!(event, chat::Event::Wakeable { can: false })), "the window is told that the agent cannot be let go of now: {told:?}");
    let bad: Vec<&str> = told.iter().filter_map(|event| if let chat::Event::Note { text, bad: true } = event { Some(text.as_str()) } else { None }).collect();
    assert!(bad.iter().any(|text| text.contains("cannot go back to a session")), "the Thread says why: {told:?}");
    assert!(!told.iter().any(|event| matches!(event, chat::Event::Hello { ready: true, .. })), "the Thread is not said to be up: {told:?}");
    assert_eq!(prompts_sent(&talk), ["hi"], "the message that waited is not sent to a session that is not the Thread's: {:?}", talk.sent_methods());
}

#[test]
fn what_the_window_is_told_of_forks_and_pictures_follows_the_program_that_is_begun_again() {
    let rich = || json!({"loadSession": true, "promptCapabilities": {"image": true}, "sessionCapabilities": {"fork": {}}});
    let bare = || json!({"loadSession": true});
    for (first, now, (forks, takes)) in [(rich(), bare(), (false, false)), (bare(), rich(), (true, true))] {
        let mut talk = begun_again(first);
        says_itself(&mut talk, now);
        let told = talk.heard();
        let fork = told.iter().rev().find_map(|event| if let chat::Event::Forkable { can } = event { Some(*can) } else { None });
        let image = told.iter().rev().find_map(|event| if let chat::Event::Takes { image } = event { Some(*image) } else { None });
        assert_eq!((fork, image), (Some(forks), Some(takes)), "what the window is told is what this program says, and nothing of the one before it: {told:?}");
    }
}
