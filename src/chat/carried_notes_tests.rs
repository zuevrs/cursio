//! The window's own notes across a replay from the beginning (`b968`): `Reset` takes the rows out and the replay brings only what the agent said, so the
//! lines that the window wrote (`Model set to ...`) are kept with the number of the person's messages before each and put back where the replay has said as many.
//! The order of a replay is that of `Engine::window_resend`: `Reset`, `Hello`, the rows.

use super::*;

fn user(text: &str) -> Event {
    Event::User { text: text.into(), queued: false, files: Vec::new() }
}

fn said(text: &str) -> Event {
    Event::Said { text: text.into(), fresh: true }
}

fn done() -> Event {
    Event::Done { how: How::Fine, words: "done".into(), secs: 1 }
}

fn hello(session: &str) -> Event {
    Event::Hello { who: "Claude".into(), cwd: "/w".into(), ready: true, session: Some(session.into()) }
}

fn told(log: &mut ChatLog, events: Vec<Event>) {
    for event in events {
        log.apply(event);
    }
}

fn note(log: &mut ChatLog, text: &str) {
    log.put(Item::Note { text: text.into(), bad: false });
}

/// What the Thread shows, one short line for each row.
fn shape(log: &ChatLog) -> Vec<String> {
    log.items
        .iter()
        .map(|item| match item {
            Item::User { text, queued: false, .. } => format!("you: {text}"),
            Item::User { text, queued: true, .. } => format!("waits: {text}"),
            Item::Said(text) => format!("agent: {text}"),
            Item::Footer { .. } => "done".to_string(),
            Item::Note { text, bad: false } => format!("note: {text}"),
            other => format!("{other:?}"),
        })
        .collect()
}

/// A Thread of two turns with a line of the window's before the first message, one between the turns and one after the second (the way a person
/// changes the model, then how much it thinks, then the mode).
fn two_turns() -> ChatLog {
    let mut log = ChatLog::default();
    told(&mut log, vec![hello("s1")]);
    note(&mut log, "Model set to Alpha.");
    told(&mut log, vec![user("one"), said("A1"), done()]);
    note(&mut log, "Thinking set to Low.");
    told(&mut log, vec![user("two"), said("A2"), done()]);
    note(&mut log, "Mode set to Plan.");
    log
}

const WHOLE: [&str; 9] =
    ["note: Model set to Alpha.", "you: one", "agent: A1", "done", "note: Thinking set to Low.", "you: two", "agent: A2", "done", "note: Mode set to Plan."];

/// What the agent tells of that conversation again: all it said and none of what the window wrote.
fn replay(session: &str) -> Vec<Event> {
    vec![Event::Reset, hello(session), user("one"), said("A1"), done(), user("two"), said("A2"), done()]
}

#[test]
fn a_replay_from_the_start_gives_the_notes_of_the_window_back_where_they_stood() {
    let mut log = two_turns();
    assert_eq!(shape(&log), WHOLE, "the Thread as it was before the replay");
    told(&mut log, replay("s1"));
    assert_eq!(shape(&log), WHOLE, "the three lines are in the places they had among the messages and the turns");
}

#[test]
fn a_note_waits_for_the_message_it_stood_before_while_the_replay_is_still_on_its_way() {
    let mut log = two_turns();
    told(&mut log, vec![Event::Reset, hello("s1"), user("one"), said("A1"), done(), user("two")]);
    // The note before every message came with the agent, the one between the turns came behind the first turn's footer; the one after the second turn
    // has not come to its place: that turn is not over.
    assert_eq!(shape(&log), ["note: Model set to Alpha.", "you: one", "agent: A1", "done", "note: Thinking set to Low.", "you: two"]);
    told(&mut log, vec![said("A2")]);
    assert_eq!(log.items.len(), 7, "{:?}", shape(&log));
    // The turn ends and its footer is where the last note comes back, behind it.
    told(&mut log, vec![done()]);
    assert_eq!(shape(&log), WHOLE);
}

#[test]
fn a_note_after_the_last_turn_comes_before_the_next_message_when_no_footer_ended_that_turn() {
    // A replay of a session that was gone back to has no footers (only a turn that is lived here is given one): the next message is the place.
    let mut log = two_turns();
    told(&mut log, vec![Event::Reset, hello("s1"), user("one"), said("A1"), user("two"), said("A2")]);
    assert_eq!(shape(&log), ["note: Model set to Alpha.", "you: one", "agent: A1", "note: Thinking set to Low.", "you: two", "agent: A2"]);
    told(&mut log, vec![user("three")]);
    assert_eq!(shape(&log)[6..], ["note: Mode set to Plan.", "you: three"]);
}

#[test]
fn a_thread_with_no_message_gets_its_notes_back_when_the_agent_is_up() {
    let mut log = ChatLog::default();
    told(&mut log, vec![hello("s1")]);
    note(&mut log, "Model set to Alpha.");
    note(&mut log, "Thinking set to Low.");
    told(&mut log, vec![Event::Reset]);
    assert!(log.items.is_empty(), "a replay begins with nothing: the pane puts the rows above the session in an empty log");
    told(&mut log, vec![hello("s1")]);
    assert_eq!(shape(&log), ["note: Model set to Alpha.", "note: Thinking set to Low."]);
}

#[test]
fn a_replay_of_another_session_is_not_given_the_notes_of_the_one_before() {
    // The Thread was moved to another session (`swap_done`): the lines say what was done to a conversation that is not this one.
    let mut log = two_turns();
    told(&mut log, replay("s2"));
    assert_eq!(shape(&log), ["you: one", "agent: A1", "done", "you: two", "agent: A2", "done"]);
    told(&mut log, vec![user("three")]);
    assert_eq!(log.items.len(), 7, "nothing comes back later either: {:?}", shape(&log));
}

#[test]
fn the_note_of_a_switch_and_the_rows_of_the_agent_before_are_not_carried_a_second_time() {
    // The pane puts these again itself after a Reset (`Terminal::put_above_again`): a copy that a replay carried too would make each of them twice.
    const SEAM: &str = "Continued with Beta \u{b7} Summary";
    let mut log = ChatLog::default();
    log.put_by(Item::User { text: "earlier".into(), queued: false, files: Vec::new() }, "Alpha");
    log.put_by(Item::Note { text: "Model set to Gamma.".into(), bad: false }, "Alpha");
    log.put(Item::Note { text: SEAM.into(), bad: false });
    told(&mut log, vec![hello("s1")]);
    note(&mut log, "Mode set to Plan.");
    told(&mut log, vec![Event::Reset]);
    let carried: Vec<&str> = log.carried.notes.iter().map(|(_, text)| text.as_str()).collect();
    assert_eq!(carried, ["Mode set to Plan."], "only the line of the window that was put after the switch");
}

#[test]
fn a_second_replay_before_the_first_one_is_over_keeps_what_has_not_come_back() {
    let mut log = two_turns();
    told(&mut log, vec![Event::Reset, hello("s1"), user("one"), said("A1"), done()]);
    assert_eq!(shape(&log).len(), 5, "{:?}", shape(&log));
    // The link is lost again before the rest came: the notes that came back and the ones that did not are all kept, in their order.
    told(&mut log, replay("s1"));
    assert_eq!(shape(&log), WHOLE);
}

#[test]
fn a_note_that_the_window_puts_after_a_replay_is_an_ordinary_note() {
    let mut log = two_turns();
    told(&mut log, replay("s1"));
    note(&mut log, "Model set to Beta.");
    assert_eq!(shape(&log).last().map(String::as_str), Some("note: Model set to Beta."));
    assert!(log.carried.notes.is_empty(), "nothing waits");
    told(&mut log, vec![user("three")]);
    assert_eq!(shape(&log).len(), 11, "{:?}", shape(&log));
}
