//! What the Thread's log makes of what a command says it is FOR (b2311, and his A1038a): the words are on the call itself (`Tool::purpose`), in every state of it, and never in the
//! table that the cards of child agents read (`ChatLog::assigned`). Before the row of a command said them, they were kept in a table of their own for the command at work, bounded,
//! and gone at its end, for the live line alone; the row says them now, and a row that is over says them as one that is at work does, so the words stay with the call. The
//! rows themselves are what `command_card` pins, and the live line's reading of them `live_line_purpose`.

use crate::chat::{ChatLog, Event, How, Item, PreviewRow, ToolState};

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

/// What the call `id` says it is for, as the row of the Thread reads it.
fn purpose_of(log: &ChatLog, id: &str) -> Option<String> {
    log.items
        .iter()
        .find_map(|item| match item {
            Item::Tool(tool) if tool.id == id => Some(tool.purpose.clone()),
            _ => None,
        })
        .flatten()
}

#[test]
fn what_a_command_is_for_is_on_its_call_at_work_and_stays_when_it_ends() {
    let mut log = told(vec![begun("b1", "execute"), assigned("b1", "Builds the binary")]);
    assert_eq!(purpose_of(&log, "b1").as_deref(), Some("Builds the binary"));
    assert!(log.assigned.is_empty(), "it is not what a child agent was sent to do, and the cards of those are read from that table");
    log.apply(over("b1"));
    // Mended to his A1038a: the row of a command that is over says what it was for (`Ran Builds the binary`), so the call keeps the words; the table that dropped them at the end is gone.
    assert_eq!(purpose_of(&log, "b1").as_deref(), Some("Builds the binary"), "the row of a command that is over says what it was for");
}

#[test]
fn words_for_a_command_that_is_over_are_kept_on_it_and_words_for_a_call_that_is_not_a_command_are_kept_as_they_were() {
    // Mended to his A1038a: a session that is told again has its calls over already, and the row says their words, so a late line for a call that ended is kept on it.
    let log = told(vec![begun("b1", "execute"), over("b1"), assigned("b1", "Too late")]);
    assert_eq!(purpose_of(&log, "b1").as_deref(), Some("Too late"));
    assert!(!log.assigned.contains_key("b1"), "a late line does not fill the table of the child agents either");
    let log = told(vec![assigned("unknown", "Words of a call that is not here yet")]);
    assert_eq!(log.assigned.get("unknown").map(String::as_str), Some("Words of a call that is not here yet"), "what was true of the other table stays");
    assert_eq!(purpose_of(&log, "unknown"), None);
    let log = told(vec![begun("t1", "subagent"), assigned("t1", "Read the parser and say what it does")]);
    assert_eq!(log.assigned.get("t1").map(String::as_str), Some("Read the parser and say what it does"), "a helper's card has its words where it had them");
    assert_eq!(purpose_of(&log, "t1"), None, "and a helper is no command");
}

#[test]
fn the_commands_of_a_long_thread_keep_their_words_on_their_calls_and_never_fill_the_table_that_the_cards_of_child_agents_read() {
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
    assert!(log.items.iter().filter(|item| matches!(item, Item::Tool(tool) if tool.kind == "execute")).all(|item| matches!(item, Item::Tool(tool) if tool.purpose.as_deref() == Some("Runs something"))), "every command keeps its words");
    assert_eq!(log.assigned.get("t1").map(String::as_str), Some("Read src/chat.rs and say which module owns the rows."), "the child's card has its words");
    assert_eq!(log.assigned.len(), 1);
}

#[test]
fn the_end_of_the_turn_and_of_the_program_leave_the_words_on_the_calls_that_the_rows_say() {
    // Mended to his A1038a: there is no table of the commands at work to empty at the end of the turn, the program or the conversation; the words are part of the calls, which stay as rows.
    let mut log = told(vec![begun("b1", "execute"), assigned("b1", "Builds"), over("b1"), begun("b2", "execute"), assigned("b2", "Tests")]);
    log.apply(done());
    assert_eq!(purpose_of(&log, "b1").as_deref(), Some("Builds"));
    assert_eq!(purpose_of(&log, "b2").as_deref(), Some("Tests"), "a call that the turn left at work is a row too");
    log.apply(Event::Over);
    assert_eq!(purpose_of(&log, "b2").as_deref(), Some("Tests"));
    assert!(log.assigned.is_empty());
}

#[test]
fn a_conversation_told_again_from_its_beginning_has_the_words_that_it_is_told() {
    let mut log = told(vec![begun("b1", "execute"), assigned("b1", "Builds")]);
    assert!(purpose_of(&log, "b1").is_some());
    log.apply(Event::Reset);
    assert_eq!(purpose_of(&log, "b1"), None, "the old rows are gone with their words");
    for event in [begun("b1", "execute"), assigned("b1", "Builds again"), over("b1")] {
        log.apply(event);
    }
    assert_eq!(purpose_of(&log, "b1").as_deref(), Some("Builds again"));
}

#[test]
fn words_that_a_command_says_again_take_the_place_of_the_old_ones() {
    let mut events = vec![begun("first", "execute"), assigned("first", "Builds the binary")];
    for at in 0..100 {
        let id = format!("b{at}");
        events.push(begun(&id, "execute"));
        events.push(assigned(&id, "Runs something"));
    }
    events.push(assigned("first", "Builds the release binary"));
    let log = told(events);
    assert_eq!(purpose_of(&log, "first").as_deref(), Some("Builds the release binary"));
}

#[test]
fn a_call_that_a_later_turn_numbers_as_an_earlier_one_did_has_its_own_words_and_not_the_old_ones() {
    // What an agent numbers its calls by is its own and may begin again with the next turn: the new call is a new row and says nothing until its agent does.
    let mut log = told(vec![
        Event::User { text: "one".into(), queued: false, files: Vec::new() },
        begun("b1", "execute"),
        assigned("b1", "Builds"),
        over("b1"),
        done(),
        Event::User { text: "two".into(), queued: false, files: Vec::new() },
        begun("b1", "execute"),
    ]);
    let tools: Vec<_> = log.items.iter().filter_map(|item| match item { Item::Tool(tool) => Some((tool.state, tool.purpose.clone())), _ => None }).collect();
    assert_eq!(tools, [(ToolState::Done, Some("Builds".to_string())), (ToolState::Running, None)]);
    log.apply(assigned("b1", "Tests"));
    let tools: Vec<_> = log.items.iter().filter_map(|item| match item { Item::Tool(tool) => Some(tool.purpose.clone()), _ => None }).collect();
    assert_eq!(tools, [Some("Builds".to_string()), Some("Tests".to_string())], "the words go to the call of this turn");
}

#[test]
fn the_words_that_a_replay_tells_while_a_preview_stands_are_on_its_calls_when_the_preview_is_over() {
    // The agent's replay of a session is put together behind the rows of a preview and takes their place whole at `Hello { ready: true }`; the words of its commands are told between its
    // calls, so they go where the calls are, and a Thread that was opened over a preview has the same words as one that was not.
    let mut log = ChatLog::default();
    log.apply(Event::Preview { rows: vec![PreviewRow { user: true, text: "build it".into(), at: None }] });
    assert!(log.previewing());
    for event in [begun("b1", "execute"), assigned("b1", "Builds the binary"), over("b1"), begun("t1", "subagent"), assigned("t1", "Read the parser")] {
        log.apply(event);
    }
    log.apply(Event::Hello { who: "Claude Code".into(), cwd: "/w".into(), ready: true, session: Some("s-1".into()) });
    assert!(!log.previewing(), "the agent is up");
    assert_eq!(purpose_of(&log, "b1").as_deref(), Some("Builds the binary"));
    assert_eq!(purpose_of(&log, "t1"), None);
    assert_eq!(log.assigned.get("t1").map(String::as_str), Some("Read the parser"), "a helper's words are where they were");
    assert!(!log.assigned.contains_key("b1"));
}
