//! The note of a switch above the pointer (`build87_thread_first_next`, t3). A Thread that went on with another agent in its own pane has the window's
//! own note (`Continued with Beta · Summary`) above the new agent's first message, the pointer to the brief; the agent's session holds only the
//! pointer, so a log that is told that session again from its beginning (a window opened again, a pane that is attached to) puts the note back
//! above the pointer from its `seam`, and nowhere else.

use super::*;
use crate::handoff::{self, CONTINUED, Where};

const SEAM: &str = "Continued with Beta \u{b7} Summary";

fn pointer() -> String {
    handoff::first_prompt("Alpha", "/work/app", Where::File(std::path::Path::new("/data/handoffs/alpha-to-beta.md")))
}

fn user(text: &str) -> Event {
    Event::User { text: text.into(), queued: false, files: Vec::new() }
}

fn told(log: &mut ChatLog, events: Vec<Event>) {
    for event in events {
        log.apply(event);
    }
}

/// The log of a window that was opened again: it keeps the note from the saved Thread, and is told the session from its beginning.
fn kept() -> ChatLog {
    ChatLog { seam: Some(SEAM.to_string()), ..ChatLog::default() }
}

fn is_the_note(item: &Item) -> bool {
    matches!(item, Item::Note { text, bad: false } if text == SEAM)
}

#[test]
fn a_session_told_from_its_beginning_has_the_note_above_the_pointer_that_began_it() {
    let mut log = kept();
    told(&mut log, vec![Event::Reset, user(&pointer()), Event::Said { text: "Carrying on.".into(), fresh: true }]);
    assert!(is_the_note(&log.items[0]), "{:?}", log.items);
    assert!(matches!(&log.items[1], Item::User { text, .. } if handoff::carried_from(text).is_some()), "{:?}", log.items);
    assert_eq!(log.items.len(), 3);
}

#[test]
fn the_note_of_a_switch_that_the_window_puts_is_the_seam_and_a_session_told_again_keeps_it() {
    let mut log = ChatLog::default();
    log.put(Item::Note { text: SEAM.to_string(), bad: false });
    assert_eq!(log.seam.as_deref(), Some(SEAM));
    // The pane went on with the note in its place, the pointer comes after it: nothing is put a second time.
    told(&mut log, vec![user(&pointer())]);
    assert_eq!(log.items.iter().filter(|item| is_the_note(item)).count(), 1, "{:?}", log.items);
    // The session is told again from its beginning (the old messages and the window's note are not in it): the note is back above the pointer.
    told(&mut log, vec![Event::Reset, user(&pointer())]);
    assert!(is_the_note(&log.items[0]) && matches!(&log.items[1], Item::User { .. }), "{:?}", log.items);
}

#[test]
fn a_note_that_says_something_else_is_no_seam() {
    let mut log = ChatLog::default();
    log.put(Item::Note { text: "Reconnected".to_string(), bad: false });
    log.put(Item::Note { text: format!("{CONTINUED}Beta \u{b7} Summary"), bad: true });
    assert_eq!(log.seam, None, "a note that is not the switch's, or that is a failure");
}

#[test]
fn a_message_that_is_not_the_pointer_gets_no_note() {
    let mut log = kept();
    told(&mut log, vec![user("carry on with the parser")]);
    assert_eq!(log.items.len(), 1, "{:?}", log.items);
    assert!(matches!(&log.items[0], Item::User { .. }));
}

#[test]
fn the_pointer_that_comes_after_something_was_said_is_a_message_of_a_person() {
    // The note stands above the pointer that BEGAN the session: the same words said later are not that message.
    let mut log = kept();
    told(&mut log, vec![user("hello"), Event::Said { text: "Hi.".into(), fresh: true }, user(&pointer())]);
    assert!(!log.items.iter().any(is_the_note), "{:?}", log.items);
}

#[test]
fn a_log_with_no_seam_puts_nothing_above_a_pointer() {
    // A hand-off to a new tab types the pointer as the first message of the new Thread: there it is the person's own message, as it was.
    let mut log = ChatLog::default();
    told(&mut log, vec![Event::Reset, user(&pointer())]);
    assert_eq!(log.items.len(), 1, "{:?}", log.items);
}

#[test]
fn the_note_that_was_put_above_the_pointer_stays_when_the_agent_comes_up_after_the_replay() {
    // `Hello { ready: true }` takes away the notes that tell how the start went; what the window put itself stays.
    let mut log = kept();
    told(
        &mut log,
        vec![
            Event::Reset,
            Event::Hello { who: "Beta".into(), cwd: "/w".into(), ready: false, session: None },
            user(&pointer()),
            Event::Hello { who: "Beta".into(), cwd: "/w".into(), ready: true, session: None },
        ],
    );
    assert!(log.items.iter().any(is_the_note), "{:?}", log.items);
}
