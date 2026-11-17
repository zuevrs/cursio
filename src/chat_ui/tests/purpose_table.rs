//! What the Thread's log makes of what a command says it is FOR (b2311): the words are kept for the command at work and never in the table that the cards of child agents read
//! (`ChatLog::purposes`), they are bounded, and they go with the command's end and with the turn's. Only the live line reads them: the rows are what `command_row_plain` pins.

use crate::chat::{ChatLog, Event, How};

fn told(events: Vec<Event>) -> ChatLog {
    let mut log = ChatLog::default();
    for event in events {
        log.apply(event);
    }
    log
}

fn begun(id: &str, kind: &str) -> Event {
    Event::ToolBegan { id: id.into(), title: "Run it".into(), kind: kind.into(), parent: None, agent: None, args: None }
}

fn assigned(id: &str, text: &str) -> Event {
    Event::Assigned { id: id.into(), text: text.into() }
}

fn over(id: &str) -> Event {
    Event::ToolEnded { id: id.into(), title: "Ran it".into(), ok: true, details: Vec::new(), stopped: false }
}

fn done() -> Event {
    Event::Done { how: How::Fine, words: "done".into(), secs: 1 }
}

#[test]
fn what_a_command_is_for_is_kept_for_the_command_at_work_and_goes_when_it_ends() {
    let mut log = told(vec![begun("b1", "execute"), assigned("b1", "Builds the binary")]);
    assert_eq!(log.purpose_of("b1"), Some("Builds the binary"));
    assert!(log.assigned.is_empty(), "it is not what a child agent was sent to do, and the cards of those are read from that table");
    log.apply(over("b1"));
    assert_eq!(log.purpose_of("b1"), None, "a command that is over has no line of what it is for: its row says how it went");
}

#[test]
fn words_for_a_command_that_is_not_at_work_are_dropped_and_words_for_a_call_that_is_not_a_command_are_kept_as_they_were() {
    let log = told(vec![begun("b1", "execute"), over("b1"), assigned("b1", "Too late")]);
    assert_eq!(log.purpose_of("b1"), None);
    assert!(!log.assigned.contains_key("b1"), "nor does a late line fill the other table");
    let log = told(vec![assigned("unknown", "Words of a call that is not here yet")]);
    assert_eq!(log.assigned.get("unknown").map(String::as_str), Some("Words of a call that is not here yet"), "what was true of the other table stays");
    assert_eq!(log.purpose_of("unknown"), None);
    let log = told(vec![begun("t1", "subagent"), assigned("t1", "Read the parser and say what it does")]);
    assert_eq!(log.assigned.get("t1").map(String::as_str), Some("Read the parser and say what it does"), "a helper's card has its words where it had them");
    assert_eq!(log.purpose_of("t1"), None, "and a helper is no command");
}

#[test]
fn the_commands_of_a_long_thread_never_fill_the_table_that_the_cards_of_child_agents_read() {
    let mut events = Vec::new();
    for at in 0..450 {
        let id = format!("b{at}");
        events.push(begun(&id, "execute"));
        events.push(assigned(&id, "Runs something"));
        events.push(over(&id));
    }
    events.push(begun("t1", "subagent"));
    events.push(assigned("t1", "Read src/chat.rs and say which module owns the rows."));
    let log = told(events);
    assert!(log.purposes.is_empty(), "every command ended: nothing is kept");
    assert_eq!(log.assigned.get("t1").map(String::as_str), Some("Read src/chat.rs and say which module owns the rows."), "the child's card has its words");
    assert_eq!(log.assigned.len(), 1);
}

#[test]
fn what_commands_are_for_is_bounded_while_they_are_at_work_and_the_end_of_the_turn_takes_it_all() {
    let mut events = Vec::new();
    for at in 0..200 {
        let id = format!("b{at}");
        events.push(begun(&id, "execute"));
        events.push(assigned(&id, "Runs something"));
    }
    let mut log = told(events);
    assert!(log.purposes.len() <= 64, "{} are kept", log.purposes.len());
    assert_eq!(log.purpose_of("b0"), Some("Runs something"), "the first are kept");
    assert_eq!(log.purpose_of("b199"), None, "and the ones that came when the table was full are not");
    assert!(log.assigned.is_empty(), "none of it went to the other table");
    log.apply(done());
    assert!(log.purposes.is_empty(), "nothing is at work when the turn is over");
}

#[test]
fn words_that_a_command_says_again_take_the_place_of_the_old_even_when_the_table_is_full() {
    let mut events = vec![begun("first", "execute"), assigned("first", "Builds the binary")];
    for at in 0..100 {
        let id = format!("b{at}");
        events.push(begun(&id, "execute"));
        events.push(assigned(&id, "Runs something"));
    }
    events.push(assigned("first", "Builds the release binary"));
    let log = told(events);
    assert_eq!(log.purpose_of("first"), Some("Builds the release binary"));
}

#[test]
fn the_end_of_the_program_and_a_conversation_told_again_from_its_beginning_take_what_commands_were_for() {
    let mut log = told(vec![begun("b1", "execute"), assigned("b1", "Builds")]);
    log.apply(Event::Over);
    assert!(log.purposes.is_empty(), "the program ended");
    let mut log = told(vec![begun("b1", "execute"), assigned("b1", "Builds")]);
    assert!(log.purpose_of("b1").is_some());
    log.apply(Event::Reset);
    assert_eq!(log.purpose_of("b1"), None);
}
