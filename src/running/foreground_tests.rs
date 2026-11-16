//! The command that is at work and what a Stop on its row ends (`b2047`, R33 of the study `research105a_thread_work_rows_vs_all`): the first program that began
//! while the one command was at work and everything that runs under it; never the agent's own, never what an earlier command left, and nothing at all while
//! two commands are at work, since the time of a beginning cannot tell whose programs they are.

use super::*;

fn secs(n: u64) -> Duration {
    Duration::from_secs(n)
}

/// The system's clock is this many seconds ahead of the engine's at the first moment, so that a start is `EPOCH` and the engine second.
const EPOCH: u64 = 2_000_000;

fn seen(pid: i32, ppid: i32, began: u64, name: &str) -> Seen {
    Seen { pid, ppid, started: EPOCH + began, name: name.to_string(), folder: Some("/work/web".to_string()), tail: Vec::new() }
}

fn look_at<'a>(at: u64, seen: &'a [Seen], panes: &'a [i32]) -> Look<'a> {
    Look { at: secs(at), unix: EPOCH + at, seen, panes }
}

/// The agent's own helper, which began long before any command, and a command's shell with the build under it and the compiler under that.
fn a_build_under_a_shell() -> Vec<Seen> {
    vec![seen(100, 1, 1, "claude helper"), seen(300, 100, 11, "zsh"), seen(301, 300, 11, "cargo build"), seen(302, 301, 12, "rustc")]
}

/// A watch with one command at work since second 10 and `procs` seen at second 13.
fn at_work(procs: &[Seen]) -> Watch {
    let mut watch = Watch::default();
    watch.began("c1", secs(10));
    watch.look(&look_at(13, procs, &[]));
    watch
}

#[test]
fn the_one_command_at_work_has_the_first_program_it_began_as_its_handle() {
    let watch = at_work(&a_build_under_a_shell());
    assert_eq!(watch.foreground(secs(13)), [Foreground { call: "c1".to_string(), pid: 300, stop: StopState::Running }], "the shell began first and nothing is above it that began with the command");
}

#[test]
fn a_stop_signals_the_handle_first_and_then_everything_under_it_and_none_of_the_agents_own() {
    let mut watch = at_work(&a_build_under_a_shell());
    let began = EPOCH + 11;
    let asked = watch.stop_command(300, secs(14));
    assert_eq!(
        asked,
        [Do { pid: 300, started: began, hard: false }, Do { pid: 301, started: began, hard: false }, Do { pid: 302, started: EPOCH + 12, hard: false }],
        "the shell, the build under it and the compiler under that; the agent's helper (100) is not among them"
    );
    assert_eq!(watch.foreground(secs(14))[0].stop, StopState::Asked, "and the row is told that it was asked");
    assert!(watch.stop_command(300, secs(15)).is_empty(), "a second press while the asking is waited for does nothing");

    watch.look(&look_at(19, &a_build_under_a_shell(), &[]));
    assert_eq!(watch.foreground(secs(19))[0].stop, StopState::Stuck, "after the wait it is still there, and says so");
    let hard = watch.stop_command(300, secs(19));
    assert_eq!(hard.len(), 3, "every program again");
    assert!(hard.iter().all(|stop| stop.hard), "and now with no asking");
}

#[test]
fn a_press_that_names_another_program_ends_nothing() {
    let mut watch = at_work(&a_build_under_a_shell());
    assert!(watch.stop_command(100, secs(14)).is_empty(), "the agent's own helper is no command's handle");
    assert!(watch.stop_command(301, secs(14)).is_empty(), "nor is a program that runs under the handle: the press names the handle only");
    assert!(watch.stop_command(4242, secs(14)).is_empty(), "nor a number that is nowhere");
    assert_eq!(watch.foreground(secs(14))[0].stop, StopState::Running, "and nothing was asked");
}

#[test]
fn two_commands_at_work_have_no_foreground_and_no_stop() {
    let mut watch = Watch::default();
    watch.began("c1", secs(10));
    watch.began("c2", secs(11));
    watch.look(&look_at(13, &a_build_under_a_shell(), &[]));
    assert!(watch.foreground(secs(13)).is_empty(), "whose programs are these? the time cannot say");
    assert!(watch.stop_command(300, secs(13)).is_empty());
}

#[test]
fn nothing_is_the_foreground_while_none_of_its_programs_is_seen() {
    let mut watch = Watch::default();
    watch.began("c1", secs(10));
    watch.look(&look_at(13, &[seen(100, 1, 1, "claude helper")], &[]));
    assert!(watch.foreground(secs(13)).is_empty(), "only the agent's helper is there: it began before the call");
    watch.look(&look_at(15, &[], &[]));
    assert!(watch.foreground(secs(15)).is_empty());
}

#[test]
fn a_program_that_began_a_second_before_the_call_is_still_the_calls_since_a_start_is_told_in_whole_seconds() {
    let mut watch = Watch::default();
    watch.began("c1", secs(10));
    watch.look(&look_at(13, &[seen(300, 1, 9, "zsh")], &[]));
    assert_eq!(watch.foreground(secs(13)).len(), 1, "second 9 is within the slack of a call that began at 10");
    let mut early = Watch::default();
    early.began("c1", secs(10));
    early.look(&look_at(13, &[seen(300, 1, 8, "zsh")], &[]));
    assert!(early.foreground(secs(13)).is_empty(), "second 8 is not");
}

#[test]
fn a_command_that_is_over_is_no_longer_the_foreground_before_any_new_look() {
    let mut watch = at_work(&a_build_under_a_shell());
    assert_eq!(watch.foreground(secs(13)).len(), 1);
    watch.ended("c1", secs(14));
    assert!(watch.foreground(secs(14)).is_empty());
    assert!(watch.stop_command(300, secs(14)).is_empty(), "and a press for it, a moment late, ends nothing");
}

#[test]
fn a_program_of_a_pane_is_never_a_member() {
    let mut watch = Watch::default();
    watch.began("c1", secs(10));
    watch.look(&look_at(13, &a_build_under_a_shell(), &[300]));
    assert!(watch.foreground(secs(13)).is_empty(), "the shell is a pane's and what runs under it is its own");
}

#[test]
fn what_an_earlier_command_left_is_not_the_foreground_and_is_not_ended_with_it() {
    let mut watch = Watch::default();
    watch.began("c0", secs(1));
    watch.ended("c0", secs(3));
    let server = seen(200, 1, 2, "npm run dev");
    watch.look(&look_at(4, std::slice::from_ref(&server), &[]));
    watch.look(&look_at(6, std::slice::from_ref(&server), &[]));
    assert_eq!(watch.rows(secs(6)).len(), 1, "the server is listed as left");

    watch.began("c1", secs(10));
    let procs = [server.clone(), seen(310, 1, 11, "sleep 30")];
    watch.look(&look_at(13, &procs, &[]));
    assert_eq!(watch.foreground(secs(13)), [Foreground { call: "c1".to_string(), pid: 310, stop: StopState::Running }]);
    let stops = watch.stop_command(310, secs(14));
    assert_eq!(stops.iter().map(|stop| stop.pid).collect::<Vec<_>>(), [310], "the server that stays is its own row's, and a Stop on the command leaves it");
}

#[test]
fn a_signal_that_could_not_be_sent_to_a_program_of_the_command_is_said_on_the_command() {
    let mut watch = at_work(&a_build_under_a_shell());
    assert_eq!(watch.stop_command(300, secs(14)).len(), 3);
    watch.failed(302, "not allowed".to_string());
    assert_eq!(watch.foreground(secs(14))[0].stop, StopState::Failed { why: "not allowed".to_string() });
    assert!(!watch.stop_command(300, secs(15)).is_empty(), "a press after a failure asks again");
}

#[test]
fn the_foreground_is_told_to_a_window_as_the_call_and_one_number_and_nothing_else() {
    let told = Foreground { call: "c1".to_string(), pid: 300, stop: StopState::Running };
    let said = serde_json::to_string(&told).unwrap();
    assert_eq!(said, r#"{"call":"c1","pid":300}"#, "a stop that was not pressed says nothing");
    assert_eq!(serde_json::from_str::<Foreground>(&said).unwrap(), told);
    let stuck = Foreground { stop: StopState::Stuck, ..told };
    assert_eq!(serde_json::from_str::<Foreground>(&serde_json::to_string(&stuck).unwrap()).unwrap(), stuck);
}
