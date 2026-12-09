//! What an agent's program prints while it starts is the one sign of life of a start that is quiet (Hermes Agent syncing the dependencies of a new data root, dsh in a new home, Antigravity): the
//! Thread's line of the start shows the last such line under its seconds. The engine tells it (`chat::Event::Printing`) once the wait has gone on for a few seconds, and again only when the line
//! changes. The lines here are plain stand-ins for what a program prints; no program runs.

use super::dialect_helpers::thread_of;
use super::*;
use crate::vendors::VendorId;

/// What the Thread was told of the last line that the agent printed, in the order it was told (none is the line taken away).
fn printing_told(talk: &Talk) -> Vec<Option<String>> {
    talk.chat.iter().filter_map(|event| if let chat::Event::Printing { line } = event { Some(line.clone()) } else { None }).collect()
}

/// The clock goes on by `by` and the engine is ticked once.
fn tick_after(talk: &mut Talk, by: Duration) {
    talk.later(by);
    talk.ev(Ev::Tick);
}

fn line(words: &str) -> Option<String> {
    Some(words.to_string())
}

#[test]
fn the_last_line_the_agent_printed_is_told_once_the_start_is_a_few_seconds_old_and_again_only_when_it_changes() {
    for vendor in [VendorId::Hermes, VendorId::Claude, VendorId::OpenCode] {
        let name = vendor.spec().display_name;
        let mut talk = Talk::new(thread_of(vendor));
        talk.ev(Ev::Start);
        talk.ev(Ev::Log("Loading plugins".to_string()));
        tick_after(&mut talk, Duration::from_secs(2));
        assert!(printing_told(&talk).is_empty(), "{name}: a start that is quick says nothing: {:?}", talk.chat);
        tick_after(&mut talk, Duration::from_secs(5));
        assert_eq!(printing_told(&talk), [line("Loading plugins")], "{name}");
        tick_after(&mut talk, Duration::from_secs(1));
        assert_eq!(printing_told(&talk).len(), 1, "{name}: the same line is not told again");
        talk.ev(Ev::Log("Syncing 14 packages".to_string()));
        talk.ev(Ev::Log("  Syncing 15 packages  ".to_string()));
        tick_after(&mut talk, Duration::from_secs(1));
        assert_eq!(printing_told(&talk), [line("Loading plugins"), line("Syncing 15 packages")], "{name}: the newest line, at the next tick, as the program printed it but for its blanks");
    }
}

#[test]
fn a_program_that_prints_nothing_tells_the_line_of_the_start_nothing() {
    let mut talk = Talk::new(thread_of(VendorId::Hermes));
    talk.ev(Ev::Start);
    for _ in 0..4 {
        tick_after(&mut talk, Duration::from_secs(4));
    }
    assert!(printing_told(&talk).is_empty(), "{:?}", talk.chat);
}

#[test]
fn the_line_is_told_through_the_wait_for_the_session_and_not_once_the_agent_is_up() {
    let mut talk = Talk::new(thread_of(VendorId::Hermes));
    talk.ev(Ev::Start);
    let answer = json!({"jsonrpc": "2.0", "id": last_id(&talk), "result": {
        "protocolVersion": 1, "agentInfo": {"name": "hermes-agent", "version": "0.23.6"}, "agentCapabilities": {"loadSession": true}, "authMethods": [],
    }});
    talk.hears(answer);
    assert!(talk.sent_methods().iter().any(|method| method == "session/new"), "the handshake is answered and the session is asked for: {:?}", talk.sent_methods());
    talk.ev(Ev::Log("Opening the session".to_string()));
    tick_after(&mut talk, Duration::from_secs(7));
    assert_eq!(printing_told(&talk), [line("Opening the session")], "the wait for the session is part of the start");
    talk.hears(json!({"jsonrpc": "2.0", "id": last_id(&talk), "result": {"sessionId": "s1"}}));
    talk.ev(Ev::Log("Ready for work".to_string()));
    tick_after(&mut talk, Duration::from_secs(10));
    assert_eq!(printing_told(&talk).len(), 1, "once the Thread is up the line of the start is gone, and a line that the agent prints later is no part of it: {:?}", printing_told(&talk));
}

#[test]
fn a_connection_that_is_made_again_takes_the_line_of_the_one_before_away_and_tells_its_own() {
    let mut talk = Talk::new(thread_of(VendorId::Hermes));
    talk.ev(Ev::Start);
    talk.ev(Ev::Log("old connection".to_string()));
    tick_after(&mut talk, Duration::from_secs(7));
    assert_eq!(printing_told(&talk), [line("old connection")]);
    // The handshake is begun again, as a start that ended before it answered is: the line of the program before it is not the new one's.
    talk.ev(Ev::Start);
    assert_eq!(printing_told(&talk), [line("old connection"), None]);
}

#[test]
fn what_the_window_keeps_of_it_is_the_newest_line_and_no_row() {
    let mut talk = Talk::new(thread_of(VendorId::Hermes));
    talk.ev(Ev::Start);
    talk.ev(Ev::Log("first".to_string()));
    tick_after(&mut talk, Duration::from_secs(7));
    talk.ev(Ev::Log("second".to_string()));
    tick_after(&mut talk, Duration::from_secs(1));
    let (mut with, mut without) = (chat::ChatLog::default(), chat::ChatLog::default());
    for event in &talk.chat {
        with.apply(event.clone());
        if !matches!(event, chat::Event::Printing { .. }) {
            without.apply(event.clone());
        }
    }
    assert_eq!(with.printing.as_deref(), Some("second"));
    assert_eq!(with.items.len(), without.items.len(), "the line is no row of the Thread: {:?}", with.items);
}
