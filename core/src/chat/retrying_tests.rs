//! A turn that failed in a way that may pass is sent again by itself (`acp::engine::retry`), and the engine tells the Thread so with
//! `Event::Retrying`: which try of how many, and how many whole seconds are left before it goes. The log holds that as `ChatLog::retrying`
//! for the working line (`chat_ui::live_line`); it is no row of the conversation, and the next thing the agent says or does takes it away.

use super::*;

fn retrying(attempt: u32, left: Option<u64>) -> Event {
    Event::Retrying { attempt, of: 3, left }
}

/// A turn that has begun and is at work: his message, and nothing else yet.
fn at_work() -> ChatLog {
    let mut log = ChatLog::default();
    for event in [Event::User { text: "fix the build".into(), queued: false, files: Vec::new() }, Event::Started, Event::Working { doing: None, secs: 0 }] {
        log.apply(event);
    }
    log
}

#[test]
fn a_wait_is_told_as_the_try_and_the_seconds_and_no_row_comes_of_it() {
    let mut log = at_work();
    assert_eq!(log.retrying, None, "a turn that fails nothing says nothing");
    log.apply(retrying(1, Some(8)));
    assert_eq!(log.retrying, Some(Retrying { attempt: 1, of: 3, left: Some(8) }));
    assert_eq!(log.items.len(), 1, "his message, and nothing else: {:?}", log.items);
    assert!(log.working.is_some(), "the turn goes on: it is at work, and waits");
    log.apply(retrying(1, Some(7)));
    assert_eq!(log.retrying.map(|tries| tries.left), Some(Some(7)), "the count goes down as it is told");
    assert_eq!(log.items.len(), 1);
}

#[test]
fn a_try_that_went_is_told_with_no_seconds_and_a_script_reads_both_in_one_line_of_the_report() {
    let mut log = at_work();
    log.apply(retrying(1, Some(8)));
    assert!(log.describe().contains(&"retrying: 1 of 3 in 8 s".to_string()), "{:?}", log.describe());
    log.apply(retrying(2, None));
    assert_eq!(log.retrying, Some(Retrying { attempt: 2, of: 3, left: None }));
    assert!(log.describe().contains(&"retrying: 2 of 3 sent".to_string()), "{:?}", log.describe());
}

#[test]
fn what_the_agent_says_or_does_ends_the_tries() {
    let began = || Event::ToolBegan { id: "t1".into(), title: "Read src/main.rs".into(), kind: "read".into(), parent: None, agent: None, args: None };
    let ends: Vec<(&str, Event)> = vec![
        ("a word", Event::Said { text: "I am back".into(), fresh: true }),
        ("a thought", Event::Thought { text: "Let me look".into() }),
        ("a call", began()),
        ("the end of the turn", Event::Done { how: How::Fine, words: "Done".into(), secs: 3 }),
        ("the end of the program", Event::Over),
    ];
    for (what, event) in ends {
        let mut log = at_work();
        log.apply(retrying(2, None));
        log.apply(event);
        assert_eq!(log.retrying, None, "{what} ends the tries");
        assert!(!log.describe().iter().any(|line| line.starts_with("retrying")), "{what}: {:?}", log.describe());
    }
}

#[test]
fn what_only_says_how_things_are_does_not_end_the_tries() {
    for (what, event) in [
        ("a note", Event::Note { text: "  the service failed; trying again in 8 s (1 of 3)".into(), bad: false }),
        ("a beat", Event::Beat),
        ("a count of tokens", Event::Usage { used: 10, size: 100, cost: None }),
        ("the same turn still at work", Event::Working { doing: None, secs: 9 }),
    ] {
        let mut log = at_work();
        log.apply(retrying(1, Some(8)));
        log.apply(event);
        assert_eq!(log.retrying.map(|tries| tries.attempt), Some(1), "{what} leaves the wait as it was");
    }
}

#[test]
fn a_new_session_forgets_the_tries() {
    let mut log = at_work();
    log.apply(retrying(1, Some(8)));
    log.apply(Event::Reset);
    assert_eq!(log.retrying, None);
}

#[test]
fn the_event_is_read_back_from_what_a_server_that_does_not_say_the_seconds_wrote() {
    let event: Event = serde_json::from_str(r#"{"t":"retrying","attempt":1,"of":3}"#).expect("a count that is not told is read as none");
    assert_eq!(event, Event::Retrying { attempt: 1, of: 3, left: None });
    let told = serde_json::to_string(&retrying(2, Some(16))).unwrap();
    assert_eq!(serde_json::from_str::<Event>(&told).unwrap(), retrying(2, Some(16)));
}
