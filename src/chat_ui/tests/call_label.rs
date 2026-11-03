//! One voice for the call that goes on (fix182 t4, b720): the row of the Thread, the pill over the field and the live line used to word one call
//! three ways (`Ran rounds='/Users/...' ...` in the row, the agent's raw title in the pill, `Running ...` in the line). These pin that the pill and
//! the line say what the row says, and that what the engine told is kept for the moments when no call is at work.

use crate::chat::{ChatLog, Event};
use crate::chat_ui::live_line::{doing_of, pill_words};

/// A Thread at work on one call of `kind` named `title`, the way the engine tells it: the call begins and the pill's words are its raw title.
fn at_work(kind: &str, title: &str) -> ChatLog {
    let mut log = ChatLog::default();
    log.apply(Event::Hello { who: "Codex".into(), cwd: "/w".into(), ready: true, session: None });
    log.apply(Event::User { text: "go".into(), queued: false, files: Vec::new() });
    log.apply(Event::Started);
    log.apply(Event::ToolBegan { id: title.into(), title: title.into(), kind: kind.into(), parent: None, agent: None, args: None });
    log.apply(Event::Working { doing: Some(title.into()), secs: 0 });
    log
}

#[test]
fn a_script_that_begins_with_an_assignment_is_said_by_what_it_runs_in_the_pill_and_in_the_line() {
    let log = at_work("execute", "rounds='/Users/me/rounds'; python3 report.py");
    assert_eq!(pill_words(&log).as_deref(), Some("Running python3 report.py"));
    assert_eq!(doing_of(&log.items).as_deref(), Some("Running python3 report.py"), "the line says what the pill says");
}

#[test]
fn the_pill_takes_the_words_of_the_row_for_a_plain_call() {
    let log = at_work("read", "Read src/main.rs");
    assert_eq!(pill_words(&log).as_deref(), Some("Reading src/main.rs"), "the agent's own `Read` is the row's `Reading`");
    let log = at_work("execute", "cargo test");
    assert_eq!(pill_words(&log).as_deref(), Some("Running cargo test"));
}

#[test]
fn a_title_that_begins_with_a_verb_of_its_own_is_not_said_with_running_in_front_of_it() {
    let log = at_work("execute", "Reading opencode's latest full answer");
    assert_eq!(pill_words(&log).as_deref(), Some("Reading opencode's latest full answer"));
    assert_eq!(doing_of(&log.items).as_deref(), Some("Reading opencode's latest full answer"), "the row keeps that verb, so does the line");
}

#[test]
fn several_calls_at_once_are_said_as_the_cards_say_them() {
    let mut log = at_work("read", "Read a.rs");
    log.apply(Event::ToolBegan { id: "b".into(), title: "Read b.rs".into(), kind: "read".into(), parent: None, agent: None, args: None });
    assert_eq!(pill_words(&log).as_deref(), Some("Reading 2 files"));
    assert_eq!(doing_of(&log.items).as_deref(), Some("Reading 2 files"));
}

#[test]
fn what_the_engine_told_stays_where_no_call_is_at_work() {
    let mut log = ChatLog::default();
    log.apply(Event::Hello { who: "Codex".into(), cwd: "/w".into(), ready: true, session: None });
    log.apply(Event::User { text: "go".into(), queued: false, files: Vec::new() });
    log.apply(Event::Started);
    log.apply(Event::Working { doing: Some("Compacting context".into()), secs: 0 });
    assert_eq!(pill_words(&log).as_deref(), Some("Compacting context"), "no call: the engine's words");
    log.apply(Event::ToolBegan { id: "1".into(), title: "Read a.rs".into(), kind: "read".into(), parent: None, agent: None, args: None });
    log.apply(Event::ToolEnded { id: "1".into(), title: "Read a.rs".into(), ok: true, details: Vec::new(), stopped: false });
    assert_eq!(pill_words(&log).as_deref(), Some("Compacting context"), "a call that ended is no call at work");
}

#[test]
fn a_stop_that_is_on_its_way_is_said_whatever_call_is_still_going() {
    let mut log = at_work("execute", "cargo test");
    log.apply(Event::Working { doing: Some(crate::chat::CANCELLING.into()), secs: 0 });
    assert_eq!(pill_words(&log).as_deref(), Some(crate::chat::CANCELLING));
}

#[test]
fn a_thread_that_is_not_at_work_has_no_words() {
    let log = ChatLog::default();
    assert_eq!(pill_words(&log), None);
}
