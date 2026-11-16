//! What the engine does for a Stop on the row of a command that is at work (`b2047`, R33 of the study `research105a_thread_work_rows_vs_all`): it tells the window
//! which program the press names (`Event::Foreground`), signals that program and every one under it when the press comes, and asks the AGENT for nothing: the
//! turn goes on, and the agent reads the command's end as it reads any other. The looks are made up and no real program runs.

use super::*;
use crate::chat::{Event, Input};
use crate::running::{Do, Foreground, Seen, StopState};

/// The system's clock at engine time zero: a process that began at engine second `n` has `EPOCH + n` for its start.
const EPOCH: u64 = 2_000_000;

fn secs(n: u64) -> Duration {
    Duration::from_secs(n)
}

fn completed(id: &str) -> Value {
    json!({"sessionUpdate": "tool_call_update", "toolCallId": id, "status": "completed"})
}

fn proc(pid: i32, ppid: i32, began: u64, name: &str) -> Seen {
    Seen { pid, ppid, started: EPOCH + began, name: name.to_string(), folder: Some("/work/web".to_string()), tail: Vec::new() }
}

/// A look made now: the system's clock keeps the engine's time.
fn looks(talk: &mut Talk, seen: Vec<Seen>) {
    let unix = EPOCH + talk.now.as_secs();
    talk.ev(Ev::Procs { unix, seen });
}

/// What the window was last told of the command at work: none told, or the list.
fn foreground_of(told: &[Event]) -> Option<Vec<Foreground>> {
    told.iter().rev().find_map(|event| match event {
        Event::Foreground { items } => Some(items.clone()),
        _ => None,
    })
}

/// A build: the agent's own helper (it began half a minute before the engine's time zero, long before the call), a shell that the command started,
/// `cargo` under it and `rustc` under that.
fn a_build() -> Vec<Seen> {
    let helper = Seen { started: EPOCH - 30, ..proc(100, 1, 0, "claude helper") };
    vec![helper, proc(300, 100, 1, "zsh"), proc(301, 300, 1, "cargo build"), proc(302, 301, 2, "rustc")]
}

/// A Thread whose agent is running `cargo build` since second 0, with the build seen at second 2.
fn at_work() -> Talk {
    let mut talk = Talk::new(Options { chat: true, prompt: Some("build it".into()), ..options(true) });
    talk.up();
    talk.update(call("c1", "cargo build --release", "execute", "in_progress"));
    talk.later(secs(2));
    looks(&mut talk, a_build());
    talk
}

#[test]
fn the_window_is_told_which_program_a_stop_on_the_command_names_once_and_none_when_the_command_is_over() {
    let mut talk = at_work();
    let told = talk.heard();
    assert_eq!(foreground_of(&told), Some(vec![Foreground { call: "c1".into(), pid: 300, stop: StopState::Running }]), "{told:?}");

    talk.later(secs(1));
    looks(&mut talk, a_build());
    assert!(foreground_of(&talk.heard()).is_none(), "the same, a moment later, is no news");

    talk.update(completed("c1"));
    talk.later(secs(2));
    looks(&mut talk, Vec::new());
    assert_eq!(foreground_of(&talk.heard()), Some(Vec::new()), "the command is over: the window is told that no command can be stopped from its row");
}

#[test]
fn a_stop_on_the_command_signals_each_of_its_programs_the_first_first_and_asks_the_agent_for_nothing() {
    let mut talk = at_work();
    talk.heard();
    let before = talk.sent_methods();
    talk.says(Input::StopRun { pid: 300 });
    assert_eq!(
        talk.stops,
        [Do { pid: 300, started: EPOCH + 1, hard: false }, Do { pid: 301, started: EPOCH + 1, hard: false }, Do { pid: 302, started: EPOCH + 2, hard: false }],
        "the shell, the build and the compiler, asked to end; the agent's own helper (100) is not among them"
    );
    assert_eq!(talk.sent_methods(), before, "nothing is asked of the agent: no cancel of the turn, no message");
    assert_eq!(foreground_of(&talk.heard()).map(|rows| rows[0].stop.clone()), Some(StopState::Asked), "and the row is told that it was asked");
}

#[test]
fn a_press_for_a_program_that_is_not_the_one_of_the_command_ends_nothing() {
    let mut talk = at_work();
    talk.heard();
    for pid in [100, 301, 302, 4242] {
        talk.says(Input::StopRun { pid });
    }
    assert!(talk.stops.is_empty(), "the agent's helper, a program under the handle and a number that is nowhere are none of them what a press on the row names: {:?}", talk.stops);
}

#[test]
fn a_press_after_the_wait_signals_every_program_again_with_no_asking_and_one_while_waiting_does_nothing() {
    let mut talk = at_work();
    talk.heard();
    talk.says(Input::StopRun { pid: 300 });
    talk.says(Input::StopRun { pid: 300 });
    assert_eq!(talk.stops.len(), 3, "a second press while the asking is waited for does nothing");

    talk.later(secs(5));
    looks(&mut talk, a_build());
    assert_eq!(foreground_of(&talk.heard()).map(|rows| rows[0].stop.clone()), Some(StopState::Stuck), "it did not end: the row says so");
    talk.says(Input::StopRun { pid: 300 });
    assert_eq!(talk.stops.len(), 6, "every program again");
    assert!(talk.stops[3..].iter().all(|stop| stop.hard), "now with no asking");
}

#[test]
fn a_window_that_comes_late_is_told_which_command_can_be_stopped_and_a_thread_begun_again_forgets_it() {
    let mut talk = at_work();
    talk.heard();
    talk.says(Input::Resend);
    let late = talk.heard();
    let rows = foreground_of(&late).expect("a window that comes late is told again");
    assert_eq!(rows.len(), 1);
    let mut log = crate::chat::ChatLog::default();
    for event in late {
        log.apply(event);
    }
    assert_eq!(log.foreground, rows, "the window's log holds what it was told");
    log.apply(Event::Reset);
    assert!(log.foreground.is_empty(), "the log of a Thread that is begun again has none");
}

#[test]
fn two_commands_at_work_at_once_are_told_to_have_none_to_stop() {
    let mut talk = at_work();
    talk.heard();
    talk.update(call("c2", "cargo test", "execute", "in_progress"));
    talk.later(secs(1));
    looks(&mut talk, a_build());
    assert_eq!(foreground_of(&talk.heard()), Some(Vec::new()), "whose programs are these? the window is told that no row has a Stop");
    talk.says(Input::StopRun { pid: 300 });
    assert!(talk.stops.is_empty());
}
