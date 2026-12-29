//! How long a Thread waits for the session that it asks an agent for (`SESSION_WITHIN`, 120 s), and the card that says its first start is longer (b2793: the very first `session/new` of a
//! Hermes Agent with a fresh home took over 120 s, and the Thread ended with `the agent said nothing for 2m after it was asked for a session`). The engine knows no agent by name: the
//! card says it (`VendorSpec::first_session_within_secs`). The clock is the engine's own and is stepped (`Talk::later`), so nothing here waits: 130 s is one call.

use super::*;

use crate::acp::engine::SESSION_WITHIN;

/// Hermes Agent as a Thread starts it (the card's own start line), with a first message, so that a session that opens is seen to be gone on with.
fn hermes() -> Options {
    Options { command: vec!["hermes".into(), "acp".into()], prompt: Some("test it".into()), ..options(true) }
}

/// A Thread that has said `initialize` and been answered, and waits for the session that it asked for: nothing else has been said, and none of its time has gone.
fn waiting_for_its_session(options: Options) -> Talk {
    let mut talk = Talk::new(options);
    up_with(&mut talk, json!({}));
    assert_eq!(talk.sent[1]["method"], "session/new", "the first thing that it asks for after the handshake");
    assert_eq!(talk.exit, None);
    talk
}

#[test]
fn the_first_session_of_hermes_may_come_after_the_wait_that_every_other_agent_is_given() {
    let mut talk = waiting_for_its_session(hermes());
    let asked = talk.sent[1]["id"].clone();
    // Past the 120 s of everyone else, and it is still waited for.
    talk.later(SESSION_WITHIN + Duration::from_secs(5));
    talk.ev(Ev::Tick);
    assert_eq!(talk.exit, None, "the Thread ended at 125 s: {}", talk.plain());
    // The session comes at 130 s, and the Thread goes on in it: its first message is sent.
    talk.later(Duration::from_secs(5));
    talk.hears(json!({"jsonrpc": "2.0", "id": asked, "result": {"sessionId": "s1"}}));
    assert_eq!(talk.exit, None, "{}", talk.plain());
    assert_eq!(talk.sent_methods().last().map(String::as_str), Some("session/prompt"), "{:?}", talk.sent_methods());
}

#[test]
fn a_hermes_that_says_nothing_for_longer_than_its_card_allows_is_given_up_on_in_the_words_of_that_time() {
    let within = Duration::from_secs(crate::vendors::VendorId::Hermes.spec().first_session_within_secs.expect("its card says that its first session is slow"));
    assert!(within > SESSION_WITHIN, "else the card says nothing that the engine does not already give");
    let mut talk = waiting_for_its_session(hermes());
    talk.later(within - Duration::from_secs(5));
    talk.ev(Ev::Tick);
    assert_eq!(talk.exit, None, "not yet: {}", talk.plain());
    talk.later(Duration::from_secs(10));
    talk.ev(Ev::Tick);
    assert_eq!(talk.exit, Some(1), "an agent that never answers is given up on at last");
    let said = format!("said nothing for {} after it was asked for a session", crate::elapsed::span(within.as_secs()));
    assert!(talk.plain().contains(&said), "the words say the time that was waited, `{said}`: {}", talk.plain());
}

#[test]
fn a_card_that_does_not_say_its_first_start_is_long_keeps_the_wait_that_it_always_had() {
    for command in [vec!["gemini", "--acp"], vec!["/opt/fake/agent", "--acp"]] {
        let mut talk = waiting_for_its_session(Options { command: command.iter().map(|word| word.to_string()).collect(), ..hermes() });
        talk.later(SESSION_WITHIN - Duration::from_secs(5));
        talk.ev(Ev::Tick);
        assert_eq!(talk.exit, None, "{command:?}: not yet");
        // The wait is `SESSION_WITHIN` and no more: a millisecond past it is the end of it, where a wait of a second more would still go on.
        talk.later(Duration::from_secs(5) + Duration::from_millis(1));
        talk.ev(Ev::Tick);
        assert_eq!(talk.exit, Some(1), "{command:?}");
        assert!(talk.plain().contains("said nothing for 2m after it was asked for a session"), "{command:?}: {}", talk.plain());
    }
}

#[test]
fn a_session_that_is_gone_back_to_is_given_the_usual_wait_for_the_home_of_that_agent_has_been_used() {
    // The first start of a card is the session that is made from nothing: one that goes back to a session of an earlier time is of a home that was used.
    let mut talk = Talk::new(Options { resume: Some("sess-9".into()), ..hermes() });
    up_with(&mut talk, json!({"loadSession": true}));
    assert_eq!(talk.sent[1]["method"], "session/load");
    talk.later(SESSION_WITHIN + Duration::from_secs(10));
    talk.ev(Ev::Tick);
    assert_eq!(talk.exit, Some(1), "{}", talk.plain());
    assert!(talk.plain().contains("said nothing for 2m after it was asked for a session"), "{}", talk.plain());
}
