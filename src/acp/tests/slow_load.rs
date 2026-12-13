//! A past Thread opens by what the window has already, and the replay that the agent is slow to tell takes its place once (`session/load` of Claude Code took 3.5 s and that of Cursor Agent 5.6 s before
//! its first row). The first frame is the last page of the session that the program read from the agent's own file before the agent was up (`Event::Preview`, `acp::preview`); the replay is kept
//! behind it and takes the place of the rows whole when the agent has told the session (`ChatLog::end_preview`); the field takes words meanwhile, and they go when the session is open. The stand-in
//! waits and then replays sixty turns, a question and an answer in each. What is pinned is the ORDER of what the window shows, never how long anything took; the same rule for a few rows is
//! `chat::preview_tests`, and the program's side of the first frame is `acp::tests::preview`.

use super::dialect_helpers::{ends_turn, say};
use super::*;
use crate::acp::preview::Gate;
use crate::chat::{ChatLog, Item, PreviewRow};

const TURNS: usize = 60;
/// How many of the last exchanges the first frame holds.
const PAGE: usize = 8;

fn question(n: usize) -> String {
    format!("question {n}")
}

fn answer(n: usize) -> String {
    format!("answer {n}")
}

/// The words of the rows of the Thread, one line for each, of the person's side and of the agent's.
fn rows_of(log: &ChatLog) -> Vec<String> {
    log.items
        .iter()
        .map(|item| match item {
            Item::User { text, .. } => format!("user: {text}"),
            Item::Said(text) => format!("said: {text}"),
            other => format!("other: {other:?}"),
        })
        .collect()
}

/// The first frame: the last `PAGE` exchanges of the sixty.
fn last_page() -> Vec<PreviewRow> {
    (TURNS - PAGE..TURNS).flat_map(|n| [PreviewRow { user: true, text: question(n), at: None }, PreviewRow { user: false, text: answer(n), at: None }]).collect()
}

/// A Thread that goes back to `sess-9` of an agent that loads its sessions, asked for it and waiting for the replay.
fn loading() -> Talk {
    let mut talk = Talk::new(Options { resume: Some("sess-9".into()), ..chatty() });
    talk.engine.holds_preview(Gate::written());
    up_with(&mut talk, json!({"loadSession": true}));
    assert_eq!(talk.sent_methods(), ["initialize", "session/load"], "the session is asked for as soon as `initialize` is answered");
    talk
}

/// The stand-in tells one turn of the session.
fn replays(talk: &mut Talk, n: usize) {
    in_session(talk, "sess-9", user_said(&format!("m{n}"), &question(n)));
    in_session(talk, "sess-9", said(&answer(n)));
}

#[test]
fn a_past_thread_stands_in_its_last_page_while_the_agent_is_slow_and_the_replay_takes_its_place_once_in_order() {
    let mut talk = loading();
    let mut log = ChatLog::default();
    let started = talk.heard();
    assert!(!started.iter().any(|event| *event == chat::Event::Preview { rows: Vec::new() }), "an agent that loads the session does not have the first frame taken back: {started:?}");
    // The window's first frame: the start of the Thread, then the last page of the session as the program read it from the file.
    for event in started {
        log.apply(event);
    }
    log.apply(chat::Event::Preview { rows: last_page() });
    assert!(log.previewing());
    let page = rows_of(&log);
    assert_eq!((page.len(), page.first().map(String::as_str)), (PAGE * 2, Some("user: question 52")), "the last eight exchanges, in the order they were said");

    // The agent is slow: nothing of the session comes for a while, and the first frame stands as it was.
    talk.later(Duration::from_secs(6));
    talk.ev(Ev::Tick);
    let waiting = talk.heard();
    assert!(!waiting.iter().any(|event| matches!(event, chat::Event::User { .. } | chat::Event::Said { .. })), "the engine tells no row of its own while it waits: {waiting:?}");
    for event in waiting {
        log.apply(event);
    }
    assert_eq!((rows_of(&log), log.swaps), (page.clone(), 0), "the first frame stands while the agent is slow");

    // The replay comes, a turn after the other: what stands is the same after each, and no row of it is shown twice.
    for n in 0..TURNS {
        replays(&mut talk, n);
        for event in talk.heard() {
            log.apply(event);
        }
        assert_eq!(rows_of(&log), page, "after turn {n} of the replay the rows that stand are the first frame, untouched");
    }
    assert_eq!(log.swaps, 0, "the list is not built again while the replay is told");

    // The agent has told the session whole and answers `session/load`: the rows are the session's own, once, in order.
    let id = last_id(&talk);
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "result": {}}));
    let up = talk.heard();
    assert!(up.iter().any(|event| matches!(event, chat::Event::Hello { ready: true, .. })), "{up:?}");
    for event in up {
        log.apply(event);
    }
    assert!(!log.previewing());
    assert_eq!(log.swaps, 1, "the window is told once that the rows were replaced");
    let whole: Vec<String> = (0..TURNS).flat_map(|n| [format!("user: {}", question(n)), format!("said: {}", answer(n))]).collect();
    assert_eq!(rows_of(&log), whole, "every row of the session, once and in order, and no row of the first frame left over");
    let kept: Vec<Option<usize>> = (2 * (TURNS - PAGE)..2 * TURNS).map(Some).collect();
    assert_eq!(log.swapped, kept, "each row of the first frame is found at the same end of the list, so that a reader keeps the place");
}

#[test]
fn words_typed_while_the_replay_is_awaited_wait_and_go_once_when_the_session_is_open() {
    let mut talk = loading();
    talk.heard();
    talk.later(Duration::from_secs(6));
    talk.ev(Ev::Tick);
    say(&mut talk, "meanwhile");
    assert_eq!(prompts_sent(&talk), Vec::<String>::new(), "nothing is sent into a session that is still being told");
    for n in 0..TURNS {
        replays(&mut talk, n);
    }
    assert_eq!(prompts_sent(&talk), Vec::<String>::new(), "nor while the replay comes");

    let id = last_id(&talk);
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "result": {}}));
    assert_eq!(prompts_sent(&talk), ["meanwhile"], "the words go when the session is open, once");
    ends_turn(&mut talk, "end_turn");
    assert_eq!(prompts_sent(&talk), ["meanwhile"], "and are not sent again when their turn ends");
}
