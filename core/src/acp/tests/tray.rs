//! What the agent left running, as the engine tells it to the window (`build151_running_tray_and_secret_card`, t1, b869). The list itself is
//! `crate::running` and its tests are there; here is what the engine does with it: it is told the calls of the agent's commands and, now and
//! then, a look at the processes under the agent (`Ev::Procs`), and it tells the window the programs that a command left behind, again to a window
//! that comes late, and takes the Stop of a press for what it is (the first press asks, a press after the wait ends). The program is never a real
//! one: the looks are made up, as a program of the pane would read them.

use super::*;
use crate::chat::{ChatLog, Event, Input};
use crate::running::{Do, Left, Seen, StopState};

/// The system's clock at engine time zero: a process that began at engine second `n` has `EPOCH + n` for its start.
const EPOCH: u64 = 2_000_000;

fn secs(n: u64) -> Duration {
    Duration::from_secs(n)
}

fn completed(id: &str) -> Value {
    json!({"sessionUpdate": "tool_call_update", "toolCallId": id, "status": "completed"})
}

fn server(pid: i32, began: u64, name: &str) -> Seen {
    Seen { pid, ppid: 1, started: EPOCH + began, name: name.to_string(), folder: Some("/work/web".to_string()), tail: vec!["ready".to_string()] }
}

/// A look at `seen` made now: the system's clock keeps the engine's time.
fn looks(talk: &mut Talk, seen: Vec<Seen>) {
    let unix = EPOCH + talk.now.as_secs();
    talk.ev(Ev::Procs { unix, seen });
}

fn running_of(told: &[Event]) -> Option<Vec<Left>> {
    told.iter().rev().find_map(|event| match event {
        Event::Running { items } => Some(items.clone()),
        _ => None,
    })
}

fn how_many_times_told(told: &[Event]) -> usize {
    told.iter().filter(|event| matches!(event, Event::Running { .. })).count()
}

/// A Thread whose agent ran one command, that began at the start of the turn and ended two seconds later, and that has said nothing since.
fn after_a_command() -> Talk {
    let mut talk = Talk::new(Options { chat: true, prompt: Some("start the server".into()), ..options(true) });
    talk.up();
    talk.update(call("c1", "npm run dev", "execute", "in_progress"));
    talk.later(secs(2));
    talk.update(completed("c1"));
    talk.heard();
    talk
}

/// The same, with a program that the command started, seen to stay (two looks, two seconds apart): the window has been told it.
fn with_a_server() -> Talk {
    let mut talk = after_a_command();
    talk.later(secs(1));
    looks(&mut talk, vec![server(200, 1, "npm run dev")]);
    talk.later(secs(2));
    looks(&mut talk, vec![server(200, 1, "npm run dev")]);
    talk
}

#[test]
fn a_program_that_a_command_left_is_told_to_the_window_once_it_stays_and_taken_away_when_it_ends() {
    let mut talk = after_a_command();
    talk.later(secs(1));
    looks(&mut talk, vec![server(200, 1, "npm run dev")]);
    assert_eq!(how_many_times_told(&talk.heard()), 0, "seen once, it may be the last child of the command going out: nothing is told yet");
    talk.later(secs(2));
    looks(&mut talk, vec![server(200, 1, "npm run dev")]);
    let told = talk.heard();
    let rows = running_of(&told).expect("the window is told what is left");
    assert_eq!(rows.len(), 1, "{told:?}");
    assert_eq!((rows[0].pid, rows[0].name.as_str(), rows[0].since), (200, "npm run dev", EPOCH + 1));
    assert_eq!((rows[0].folder.as_deref(), rows[0].tail.as_slice(), &rows[0].stop), (Some("/work/web"), ["ready".to_string()].as_slice(), &StopState::Running));

    talk.later(secs(1));
    looks(&mut talk, vec![server(200, 1, "npm run dev")]);
    assert_eq!(how_many_times_told(&talk.heard()), 0, "the same list, a moment later, is no news");

    talk.later(secs(2));
    looks(&mut talk, Vec::new());
    assert_eq!(running_of(&talk.heard()), Some(Vec::new()), "the program ended: the window is told that nothing is left, and the chip goes");
}

#[test]
fn what_the_agent_began_before_any_command_is_its_own_and_is_not_told() {
    let mut talk = after_a_command();
    // It began half a minute before the first command, and a second one began between two commands. Since b2648 it is told, but apart: as the agent's own
    // (`Event::OwnRunning`, `tray_own.rs`), once it has stayed. What this pin keeps is that it is no part of the list of what a command left (`Event::Running`).
    let mut helper = server(100, 0, "claude helper");
    helper.started = EPOCH - 30;
    let mut between = server(101, 0, "mcp server");
    between.started = EPOCH + 9;
    for _ in 0..3 {
        talk.later(secs(10));
        looks(&mut talk, vec![helper.clone(), between.clone()]);
    }
    assert_eq!(how_many_times_told(&talk.heard()), 0);
}

#[test]
fn a_window_that_comes_late_is_told_what_is_left_again_and_a_thread_that_is_begun_again_forgets_it() {
    let mut talk = with_a_server();
    talk.heard();
    talk.says(Input::Resend);
    let late = talk.heard();
    let rows = running_of(&late).expect("a window that comes late is told again");
    assert_eq!(rows.len(), 1);
    let mut log = ChatLog::default();
    for event in late {
        log.apply(event);
    }
    assert_eq!(log.running, rows, "the window's log holds what it was told");
    log.apply(Event::Reset);
    assert!(log.running.is_empty(), "the log of a Thread that is begun again has nothing left in it");
}

#[test]
fn a_stop_asks_first_and_only_a_press_after_the_wait_ends_the_program_with_no_asking() {
    let mut talk = with_a_server();
    talk.heard();
    let started = EPOCH + 1;

    talk.says(Input::StopRun { pid: 4242 });
    assert!(talk.stops.is_empty(), "a program that is not in the list is never touched");

    talk.says(Input::StopRun { pid: 200 });
    assert_eq!(talk.stops, [Do { pid: 200, started, hard: false, also: Vec::new() }], "the first press asks the program to end");
    let told = talk.heard();
    assert_eq!(running_of(&told).map(|rows| rows[0].stop.clone()), Some(StopState::Asked), "and the card says that it was asked");

    talk.says(Input::StopRun { pid: 200 });
    assert_eq!(talk.stops.len(), 1, "a second press while the asking is waited for does nothing");

    talk.later(secs(5));
    looks(&mut talk, vec![server(200, 1, "npm run dev")]);
    assert_eq!(running_of(&talk.heard()).map(|rows| rows[0].stop.clone()), Some(StopState::Stuck), "it did not end: the card says so");

    talk.says(Input::StopRun { pid: 200 });
    assert_eq!(talk.stops.last(), Some(&Do { pid: 200, started, hard: true, also: Vec::new() }), "a press after the wait ends it with no asking");
    assert_eq!(talk.stops.len(), 2);

    talk.ev(Ev::StopFailed { pid: 200, why: "not allowed".to_string() });
    assert_eq!(running_of(&talk.heard()).map(|rows| rows[0].stop.clone()), Some(StopState::Failed { why: "not allowed".to_string() }), "a signal that could not be sent says why");
}

/// A Thread whose agent goes back to its session, one turn behind it, waiting for the next.
fn waiting_thread() -> Talk {
    let mut talk = Talk::new(Options { command: vec!["/opt/fake/claude".into(), "--acp".into()], ..chatty() });
    up_with(&mut talk, json!({"loadSession": true}));
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1"}}));
    talk.says(Input::Say { text: "start the server".into(), files: Vec::new() });
    talk.update(call("c1", "npm run dev", "execute", "in_progress"));
    talk.later(secs(2));
    talk.update(completed("c1"));
    let prompt = talk.sent.iter().rev().find(|value| value["method"] == "session/prompt").and_then(|value| value["id"].as_u64()).expect("a prompt was sent");
    talk.hears(json!({"jsonrpc": "2.0", "id": prompt, "result": {"stopReason": "end_turn"}}));
    talk.heard();
    talk
}

#[test]
fn a_thread_with_a_program_left_running_is_not_let_go_of_because_letting_the_agent_go_would_end_it() {
    let mut talk = waiting_thread();
    talk.later(secs(1));
    looks(&mut talk, vec![server(200, 1, "npm run dev")]);
    talk.later(secs(2));
    looks(&mut talk, vec![server(200, 1, "npm run dev")]);
    assert_eq!(running_of(&talk.heard()).map(|rows| rows.len()), Some(1));
    talk.says(Input::Sleep);
    assert_eq!(talk.sleeps, 0, "the program is in the agent's group, and the agent is not let go of while it runs");

    talk.later(secs(2));
    looks(&mut talk, Vec::new());
    talk.heard();
    talk.says(Input::Sleep);
    assert_eq!(talk.sleeps, 1, "when it has ended the Thread may sleep as it did");
}

#[test]
fn the_list_and_the_stop_cross_the_wire_as_they_are() {
    let left = Left { pid: 7, name: "vite".into(), folder: None, since: EPOCH, tail: Vec::new(), stop: StopState::Running };
    let said = serde_json::to_string(&Event::Running { items: vec![left.clone()] }).unwrap();
    assert!(!said.contains("stop"), "a program that was not asked is the plain one: {said}");
    assert_eq!(serde_json::from_str::<Event>(&said).unwrap(), Event::Running { items: vec![left] });
    let failed = Left { pid: 8, name: "x".into(), folder: Some("/a".into()), since: 1, tail: vec!["l".into()], stop: StopState::Failed { why: "w".into() } };
    let said = serde_json::to_string(&Event::Running { items: vec![failed.clone()] }).unwrap();
    assert_eq!(serde_json::from_str::<Event>(&said).unwrap(), Event::Running { items: vec![failed] });
    let press = serde_json::to_string(&Input::StopRun { pid: 7 }).unwrap();
    assert!(matches!(serde_json::from_str::<Input>(&press), Ok(Input::StopRun { pid: 7 })), "{press}");
}
