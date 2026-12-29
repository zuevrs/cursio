//! The line that the agent's program printed last while it starts (`Event::Printing`): held for the line of the start, taken as the seconds of an install are, and read by a window that knows less.

use super::*;

/// The last line that the agent's program printed while it starts is held for the line of the start: the newest takes the place of the one before, a line of blanks is none, the answer to
/// `initialize` is not the end of the start (the session is still to come), and the `Hello` that says the Thread is ready ends it. It is no row.
#[test]
fn the_last_line_the_agent_printed_while_it_starts_is_held_for_the_line_of_the_start_until_it_is_ready() {
    let printing = |line: &str| Event::Printing { line: Some(line.to_string()) };
    let mut log = ChatLog::default();
    log.apply(Event::Hello { who: "Hermes Agent".into(), cwd: "/".into(), ready: false, session: None });
    log.apply(printing("syncing 12 packages"));
    assert_eq!(log.printing.as_deref(), Some("syncing 12 packages"));
    log.apply(printing("syncing 13 packages"));
    assert_eq!(log.printing.as_deref(), Some("syncing 13 packages"), "the newest line takes the place of the one before");
    log.apply(Event::Printing { line: Some("   ".into()) });
    assert_eq!(log.printing, None, "a line of blanks is no line");
    log.apply(printing("opening the session"));
    log.apply(Event::Takes { image: true });
    assert_eq!(log.printing.as_deref(), Some("opening the session"), "the answer to initialize does not end the start");
    log.apply(Event::Printing { line: None });
    assert_eq!(log.printing, None, "the engine takes the line away when a connection is made again");
    log.apply(printing("again"));
    log.apply(Event::Hello { who: "Hermes Agent".into(), cwd: "/".into(), ready: true, session: Some("s1".into()) });
    assert_eq!(log.printing, None, "the Hello that says it is ready ends it");
    assert!(log.items.is_empty(), "the line is no row of the Thread: {:?}", log.items);
}

/// The line is of the wait, as the seconds of an install are: a window that hears it first still finds the beginning in what comes after it, and one that comes in the middle of a conversation
/// and hears it first still asks for the rest at the next thing. A program that is newer than the window says it with the one field that an older reading of it ignores, and one that says
/// nothing in it is read as none.
#[test]
fn the_line_printed_while_it_starts_is_taken_before_the_beginning_and_read_by_a_window_that_knows_less() {
    let printing = Event::Printing { line: Some("syncing".into()) };
    let hello = Event::Hello { who: "A".into(), cwd: "/".into(), ready: false, session: None };
    let mut early = Hearing::default();
    assert_eq!(early.hear(&printing), Next::Take);
    assert_eq!(early.hear(&hello), Next::Take, "the beginning is still the beginning, and nothing was asked");
    let mut late = Hearing::default();
    assert_eq!(late.hear(&printing), Next::Take);
    assert_eq!(late.hear(&Event::Said { text: "x".into(), fresh: false }), Next::Ask);
    assert_eq!(serde_json::from_str::<Event>(r#"{"t":"printing"}"#).unwrap(), Event::Printing { line: None });
    assert_eq!(serde_json::from_str::<Event>(r#"{"t":"printing","line":"syncing","later":1}"#).unwrap(), printing);
    assert_eq!(serde_json::to_string(&Event::Printing { line: None }).unwrap(), r#"{"t":"printing"}"#, "none is not written");
}
