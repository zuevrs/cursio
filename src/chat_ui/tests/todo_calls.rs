//! A call that updates the agent's to-do list is no row and no tool used: the plan card draws the list, and a row that said `Update todos` stood in every
//! fold and was counted in its words as `used 1 other tool`. The log does not keep the call that begins (`ChatLog::hushes`), what comes of it is dropped
//! by its id, and a call that was a row before its words said what it was is one that is not counted (`activity::count_tool`).

use super::*;
use crate::activity;
use crate::chat::{ChatLog, Event, Item, Tool, ToolState};

fn began(id: &str, title: &str, kind: &str) -> Event {
    Event::ToolBegan { id: id.into(), title: title.into(), kind: kind.into(), parent: None, agent: None, args: None }
}

fn ended(id: &str, title: &str) -> Event {
    Event::ToolEnded { id: id.into(), title: title.into(), ok: true, details: Vec::new(), stopped: false }
}

fn log_of(events: Vec<Event>) -> ChatLog {
    let mut log = ChatLog::default();
    for event in events {
        log.apply(event);
    }
    log
}

fn rows(log: &ChatLog) -> Vec<String> {
    log.items.iter().filter_map(|item| if let Item::Tool(tool) = item { Some(tool.title.clone()) } else { None }).collect()
}

fn a_turn() -> Vec<Event> {
    vec![
        Event::User { text: "do it".into(), queued: false, files: Vec::new() },
        Event::Started,
        began("t1", "Update todos", "other"),
        ended("t1", "Update todos"),
        began("r1", "Read src/a.rs", "read"),
        ended("r1", "Read src/a.rs"),
        // Claude Code words the call with the list in its title, and says it again when it ends.
        began("t2", "Update TODOs: write the parser, test it", "other"),
        Event::Output { id: "t2".into(), lines: vec![Detail::Output("Todos have been modified successfully".into())] },
        ended("t2", "Update TODOs: write the parser, test it"),
        began("e1", "Edit src/a.rs", "edit"),
        ended("e1", "Edit src/a.rs"),
        began("t3", "Update todos", "other"),
        Event::Said { text: "Done.".into(), fresh: true },
    ]
}

#[test]
fn a_call_that_updates_the_todo_list_has_no_row_and_the_calls_around_it_are_the_rows_they_were() {
    let log = log_of(a_turn());
    assert_eq!(rows(&log), ["Read src/a.rs", "Edit src/a.rs"], "{:?}", rows(&log));
    // The words that came after it do stand, where they came.
    assert!(matches!(log.items.last(), Some(Item::Said(text)) if text == "Done."), "{:?}", log.items.last());
}

#[test]
fn the_words_of_what_a_turn_did_leave_the_calls_that_update_the_list_out() {
    let log = log_of(a_turn());
    let tally = rows::run_tally(&log.items, 0, |_| false);
    assert_eq!((tally.read, tally.other), (1, 0), "{tally:?}");
    // A call that is a row all the same (its words said what it was only after it was told of) is one that is not counted either.
    let todo = Tool { id: "t".into(), title: "Update todos".into(), kind: "other".into(), state: ToolState::Done, details: Vec::new(), whole: Vec::new(), parent: None, agent: None, args: None, purpose: None };
    let mut tally = activity::Tally::default();
    activity::count_tool(&mut tally, &todo);
    assert!(tally.is_empty(), "{tally:?}");
    activity::count_tool(&mut tally, &Tool { title: "Update TODOs: one".into(), kind: "".into(), ..todo.clone() });
    assert!(tally.is_empty(), "{tally:?}");
    // And only a call of the kind that the agents give it: a command that is called so is a command.
    activity::count_tool(&mut tally, &Tool { kind: "execute".into(), ..todo });
    assert_eq!(tally.ran, 1, "{tally:?}");
}

#[test]
fn a_call_that_is_a_row_already_stays_one_and_a_call_of_another_kind_is_not_taken_for_a_todo_update() {
    let log = log_of(vec![
        began("x", "Read it", "read"),
        // The same call is told again with other words, as agents do: the row is not taken away from under the person.
        began("x", "Update todos", "other"),
        began("c", "Update todos", "execute"),
        ended("c", "Update todos"),
    ]);
    assert_eq!(rows(&log), ["Update todos", "Update todos"]);
}

#[test]
fn a_call_with_the_same_id_told_twice_and_ten_thousand_of_them_leave_the_log_as_small_as_it_was() {
    let mut events = vec![began("same", "Update todos", "other"), began("same", "Update todos", "other"), ended("same", "Update todos"), ended("same", "Update todos")];
    for at in 0..10_000 {
        let id = format!("t{at}");
        events.push(began(&id, "Update todos", "other"));
        events.push(Event::Output { id: id.clone(), lines: vec![Detail::Output(format!("{at}"))] });
        events.push(ended(&id, "Update todos"));
    }
    events.push(Event::Said { text: "Done.".into(), fresh: true });
    let log = log_of(events);
    // The first of them are not kept, and what the log holds of the rest is bounded: it is no longer a row for each of ten thousand.
    assert!(log.items.len() < 6_200, "{} items", log.items.len());
    assert!(matches!(log.items.last(), Some(Item::Said(text)) if text == "Done."));
}

fn said_of(log: &ChatLog) -> Vec<&str> {
    log.items.iter().filter_map(|item| if let Item::Said(text) = item { Some(text.as_str()) } else { None }).collect()
}

#[test]
fn the_words_before_and_after_a_call_that_is_no_row_stay_two_messages() {
    // An agent that does not name its messages says that the words after a call go on (`fresh: false`). A row stood between the two before; with none, the
    // second was glued to the end of the first (`sends it.Done.`). The call is still where the first message ended.
    let log = log_of(vec![
        Event::Said { text: "Now the list.".into(), fresh: true },
        began("td1", "Update todos", "other"),
        ended("td1", "Update todos"),
        Event::Said { text: "Done.".into(), fresh: false },
    ]);
    assert_eq!(said_of(&log), ["Now the list.", "Done."], "{:?}", said_of(&log));
    // Words that go on with no call between them are still one message, and so are the pieces that follow the first after the call.
    let log = log_of(vec![
        Event::Said { text: "Now ".into(), fresh: true },
        Event::Said { text: "the list.".into(), fresh: false },
        began("td1", "Update todos", "other"),
        Event::Said { text: "Done".into(), fresh: false },
        Event::Said { text: ".".into(), fresh: false },
    ]);
    assert_eq!(said_of(&log), ["Now the list.", "Done."], "{:?}", said_of(&log));
}

#[test]
fn a_thought_is_cut_where_such_a_call_stood_and_a_call_told_again_cuts_nothing() {
    let thought = |text: &str| Event::Thought { text: text.into() };
    let thoughts = |log: &ChatLog| -> Vec<String> { log.items.iter().filter_map(|item| if let Item::Thought(text) = item { Some(text.clone()) } else { None }).collect() };
    let log = log_of(vec![thought("First"), began("td1", "Update todos", "other"), thought("Second")]);
    assert_eq!(thoughts(&log), ["First", "Second"], "{:?}", thoughts(&log));
    // The call that is told of again in the middle of words is not a second place: the message goes on in one.
    let log = log_of(vec![
        began("td1", "Update todos", "other"),
        Event::Said { text: "Hel".into(), fresh: false },
        began("td1", "Update todos", "other"),
        Event::Said { text: "lo".into(), fresh: false },
    ]);
    assert_eq!(said_of(&log), ["Hello"], "{:?}", said_of(&log));
}
