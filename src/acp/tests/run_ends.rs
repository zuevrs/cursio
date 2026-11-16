//! What the window is told when a program that the agent left running ends (`b2043`, R28 of the study `research105a_thread_work_rows_vs_all`): ONE event, once, with
//! the program's name and how long it ran, kept with the conversation for a window that comes late. The looks are made up, as a program of the pane would read them,
//! and no real program runs.

use super::*;
use crate::chat::{ChatLog, Event, How, Input, Item};
use crate::running::{End, Seen};

/// The system's clock at engine time zero: a process that began at engine second `n` has `EPOCH + n` for its start.
const EPOCH: u64 = 2_000_000;

fn secs(n: u64) -> Duration {
    Duration::from_secs(n)
}

fn completed(id: &str) -> Value {
    json!({"sessionUpdate": "tool_call_update", "toolCallId": id, "status": "completed"})
}

fn server(pid: i32, began: u64, name: &str) -> Seen {
    Seen { pid, ppid: 1, started: EPOCH + began, name: name.to_string(), folder: Some("/work/web".to_string()), tail: Vec::new() }
}

/// A look made now: the system's clock keeps the engine's time.
fn looks(talk: &mut Talk, seen: Vec<Seen>) {
    let unix = EPOCH + talk.now.as_secs();
    talk.ev(Ev::Procs { unix, seen });
}

/// What the window was told of programs that ended, as `(name, how, seconds it ran, exit code)`.
fn ends_of(told: &[Event]) -> Vec<(String, End, u64, Option<i32>)> {
    told.iter()
        .filter_map(|event| match event {
            Event::RunEnded { name, how, secs, exit } => Some((name.clone(), *how, *secs, *exit)),
            _ => None,
        })
        .collect()
}

/// A Thread whose agent ran `npm run dev`, which began at second 1, was seen to stay, and is listed since second 5 (the window has been told it).
fn with_a_server() -> Talk {
    let mut talk = Talk::new(Options { chat: true, prompt: Some("start the server".into()), ..options(true) });
    talk.up();
    talk.update(call("c1", "npm run dev", "execute", "in_progress"));
    talk.later(secs(2));
    talk.update(completed("c1"));
    talk.later(secs(1));
    looks(&mut talk, vec![server(200, 1, "npm run dev")]);
    talk.later(secs(2));
    looks(&mut talk, vec![server(200, 1, "npm run dev")]);
    talk.heard();
    talk
}

#[test]
fn a_program_that_was_listed_and_ends_is_told_to_the_window_once_with_its_name_and_how_long_it_ran() {
    let mut talk = with_a_server();
    talk.later(secs(2));
    looks(&mut talk, vec![server(200, 1, "npm run dev")]);
    assert!(ends_of(&talk.heard()).is_empty(), "while it is there nothing is told");

    talk.later(secs(58));
    looks(&mut talk, Vec::new());
    let told = talk.heard();
    assert_eq!(ends_of(&told), [("npm run dev".to_string(), End::Ended, 64, None)], "it began at second 1 and the look that missed it is at 65; its exit code is not known, so none is told: {told:?}");

    talk.later(secs(2));
    looks(&mut talk, Vec::new());
    assert!(ends_of(&talk.heard()).is_empty(), "and it is not told again");
}

#[test]
fn a_program_that_the_person_stopped_is_told_as_stopped() {
    let mut talk = with_a_server();
    talk.says(Input::StopRun { pid: 200 });
    assert_eq!(talk.stops.len(), 1, "the press asked the program to end");
    talk.heard();
    talk.later(secs(2));
    looks(&mut talk, Vec::new());
    assert_eq!(ends_of(&talk.heard()), [("npm run dev".to_string(), End::Stopped, 6, None)]);
}

#[test]
fn what_the_agent_began_before_any_command_is_never_told_as_ended() {
    let mut talk = Talk::new(Options { chat: true, prompt: Some("go".into()), ..options(true) });
    talk.up();
    let mut helper = server(100, 0, "claude helper");
    helper.started = EPOCH - 30;
    talk.update(call("c1", "ls", "execute", "in_progress"));
    talk.later(secs(2));
    talk.update(completed("c1"));
    for _ in 0..3 {
        talk.later(secs(10));
        looks(&mut talk, vec![helper.clone()]);
    }
    talk.later(secs(10));
    looks(&mut talk, Vec::new());
    assert!(ends_of(&talk.heard()).is_empty());
}

#[test]
fn a_window_that_comes_late_is_told_the_end_with_the_conversation_and_its_row_comes_when_the_turn_ends() {
    let mut talk = with_a_server();
    talk.later(secs(60));
    looks(&mut talk, Vec::new());
    talk.heard();
    talk.says(Input::Resend);
    let late = talk.heard();
    assert_eq!(ends_of(&late).len(), 1, "a window that is opened later is told what ended while it was away, in its place among the rest: {late:?}");
    let mut log = ChatLog::default();
    for event in late {
        log.apply(event);
    }
    // The turn of this Thread is still at work, so the line waits for its end, as it does in a window that was there all along (`chat::run_end_tests`).
    assert!(log.items.iter().all(|item| !matches!(item, Item::RunEnded { .. })), "{:?}", log.items);
    log.apply(Event::Done { how: How::Fine, words: "done".into(), secs: 1 });
    let ends: Vec<&Item> = log.items.iter().filter(|item| matches!(item, Item::RunEnded { .. })).collect();
    assert_eq!(ends.len(), 1, "{:?}", log.items);
    assert!(matches!(ends[0], Item::RunEnded { name, how: End::Ended, secs: 64, exit: None } if name == "npm run dev"), "{ends:?}");
    assert!(matches!(log.items.last(), Some(Item::RunEnded { .. })), "it comes after the footer of the turn: {:?}", log.items);
}

#[test]
fn the_end_is_told_as_the_program_wrote_it_in_a_line_of_json_with_no_exit_when_none_is_known() {
    let told = Event::RunEnded { name: "npm run dev".into(), how: End::Ended, secs: 64, exit: None };
    let said = serde_json::to_string(&told).unwrap();
    assert!(!said.contains("exit"), "no code is told where none is known: {said}");
    assert_eq!(serde_json::from_str::<Event>(&said).unwrap(), told);
    let failed = Event::RunEnded { name: "make".into(), how: End::Ended, secs: 3, exit: Some(2) };
    assert_eq!(serde_json::from_str::<Event>(&serde_json::to_string(&failed).unwrap()).unwrap(), failed, "a code that a later reader of the program's status fills in comes through whole");
}
