//! A program that was listed as left running and is gone (`b2043`, R28 of the study `research105a_thread_work_rows_vs_all`): the list tells it once, as ended
//! or, where a Stop was pressed on it, as stopped, with how long it ran. What it does not tell: a program that was never listed, the agent's own helpers, and
//! anything at all from a look that met the bound of what is read, which cannot say what was not there.

use super::*;

fn secs(n: u64) -> Duration {
    Duration::from_secs(n)
}

/// The system's clock is this many seconds ahead of the engine's at the first moment, so that a start is `EPOCH` and the engine second.
const EPOCH: u64 = 2_000_000;

fn seen(pid: i32, ppid: i32, began: u64, name: &str) -> Seen {
    Seen { pid, ppid, started: EPOCH + began, name: name.to_string(), folder: Some("/work/web".to_string()), tail: Vec::new() }
}

fn look_at<'a>(at: u64, seen: &'a [Seen]) -> Look<'a> {
    Look { at: secs(at), unix: EPOCH + at, seen, panes: &[] }
}

/// A watch that ran one command from second 10 to second 12, saw `npm run dev` begin at 11 and has it listed since second 15.
fn with_a_server() -> (Watch, Vec<Seen>) {
    let mut watch = Watch::default();
    watch.began("c1", secs(10));
    watch.ended("c1", secs(12));
    let procs = vec![seen(200, 1, 11, "npm run dev")];
    watch.look(&look_at(13, &procs));
    watch.look(&look_at(15, &procs));
    assert_eq!(watch.rows(secs(15)).len(), 1, "the program is listed before anything is asked of its end");
    (watch, procs)
}

#[test]
fn a_listed_program_that_is_gone_at_the_next_look_is_told_once_as_ended_with_how_long_it_ran() {
    let (mut watch, procs) = with_a_server();
    watch.look(&look_at(17, &procs));
    assert!(watch.take_gone().is_empty(), "while it is there nothing is told");

    watch.look(&look_at(20, &[]));
    assert_eq!(watch.take_gone(), [Gone { name: "npm run dev".to_string(), since: EPOCH + 11, secs: 9, how: End::Ended }], "it began at second 11 and the look that missed it is at 20");
    assert!(watch.take_gone().is_empty(), "what was taken is not told again");
    watch.look(&look_at(22, &[]));
    assert!(watch.take_gone().is_empty(), "and a look at nothing, after it, has nothing more to say");
    assert!(watch.rows(secs(22)).is_empty());
}

#[test]
fn a_program_that_the_person_stopped_is_told_as_stopped_and_one_that_was_asked_and_stays_is_not_gone() {
    let (mut watch, procs) = with_a_server();
    assert!(watch.stop(200, secs(16)).is_some(), "the press asks the program to end");
    watch.look(&look_at(17, &procs));
    assert!(watch.take_gone().is_empty(), "asked, and still there: it is not gone");
    watch.look(&look_at(18, &[]));
    assert_eq!(watch.take_gone(), [Gone { name: "npm run dev".to_string(), since: EPOCH + 11, secs: 7, how: End::Stopped }]);
}

#[test]
fn a_program_that_ended_while_a_stop_was_not_pressed_on_it_says_ended_even_if_another_one_was_stopped() {
    let mut watch = Watch::default();
    watch.began("c1", secs(10));
    watch.ended("c1", secs(12));
    let procs = vec![seen(200, 1, 11, "npm run dev"), seen(201, 1, 11, "vite")];
    watch.look(&look_at(13, &procs));
    watch.look(&look_at(15, &procs));
    assert_eq!(watch.rows(secs(15)).len(), 2);
    assert!(watch.stop(201, secs(16)).is_some());
    watch.look(&look_at(18, &[]));
    let mut told = watch.take_gone();
    told.sort_by_key(|gone| gone.name.clone());
    assert_eq!(told.iter().map(|gone| (gone.name.as_str(), gone.how)).collect::<Vec<_>>(), [("npm run dev", End::Ended), ("vite", End::Stopped)]);
}

#[test]
fn a_look_that_met_the_bound_of_what_is_read_says_nothing_of_what_is_gone_and_changes_nothing() {
    let (mut watch, _) = with_a_server();
    // Seventy-two or more processes were read: the tree may be larger than what was read, and the server may be among what was left out.
    let many: Vec<Seen> = (0..HEAVY_LOOK as i32).map(|n| seen(1000 + n, 1, 1, "helper")).collect();
    watch.look(&look_at(20, &many));
    assert!(watch.take_gone().is_empty(), "a cut look cannot say that it is gone");
    assert_eq!(watch.rows(secs(20)).len(), 1, "and the list stays as it was");
    // The next look that is not cut says what is so.
    watch.look(&look_at(22, &[]));
    assert_eq!(watch.take_gone().len(), 1);
}

#[test]
fn a_process_that_never_stayed_long_enough_to_be_listed_is_never_told_as_gone() {
    let mut watch = Watch::default();
    watch.began("c1", secs(10));
    watch.ended("c1", secs(12));
    let procs = vec![seen(300, 1, 11, "cargo build")];
    watch.look(&look_at(13, &procs));
    watch.look(&look_at(14, &[]));
    assert!(watch.take_gone().is_empty(), "seen once, it was the last child of the command going out: it was never a row, so it is no end");
}

#[test]
fn the_agents_own_helpers_that_end_are_not_told() {
    let mut watch = Watch::default();
    watch.began("c1", secs(10));
    watch.ended("c1", secs(12));
    let procs = vec![seen(100, 1, 1, "claude helper")];
    for at in [13, 15, 30] {
        watch.look(&look_at(at, &procs));
    }
    watch.look(&look_at(40, &[]));
    assert!(watch.take_gone().is_empty(), "it began before any command: it is the agent's, and its end is not a thing a command left");
}
