//! A program that the agent's card names as its own machinery (`Look::own`) is no leaving of a command, though it began in a command's call and stays: OpenCode's manager of terminals, `opencode-pty`, which it starts
//! when a command first goes to the background and keeps for the session. SEEN on a real run of 2026-12-09: it stood in the tray for the command under it by a name that nobody knows, and stayed there after that
//! command had ended, so that the Thread was never let go to sleep. The model as data, with the looks made up.

use super::*;

fn secs(n: u64) -> Duration {
    Duration::from_secs(n)
}

/// The system's clock is this many seconds ahead of the engine's at the first moment, so that a start is `EPOCH` and the engine second.
const EPOCH: u64 = 4_000_000;

/// What the card of that agent names.
const OWN: &[&str] = &["opencode-pty"];

fn seen(pid: i32, ppid: i32, started_at: u64, name: &str) -> Seen {
    Seen { pid, ppid, started: EPOCH + started_at, name: name.to_string(), folder: Some("/work/web".to_string()), tail: Vec::new() }
}

/// A look at `procs` at engine second `at`, for an agent whose card names `own`.
fn look_at<'a>(at: u64, procs: &'a [Seen], own: &'a [&'a str]) -> Look<'a> {
    Look { at: secs(at), unix: EPOCH + at, seen: procs, panes: &[], own }
}

/// A watch that has seen one command's call, from second 4 to second 9.
fn after_one_command() -> Watch {
    let mut watch = Watch::default();
    watch.began("c1", secs(4));
    watch.ended("c1", secs(9));
    watch
}

/// The tree of that run: the agent's program and the helper under it from the first second, and, begun in the command's call, the manager (second 6) with the program of the command under it (second 7).
fn the_tree(under_the_manager: Option<(&str, u64)>) -> Vec<Seen> {
    let mut procs = vec![seen(100, 1, 1, "opencode"), seen(101, 100, 1, "opencode.exe"), seen(102, 101, 6, "opencode-pty")];
    if let Some((name, at)) = under_the_manager {
        procs.push(seen(103, 102, at, name));
    }
    procs
}

fn names(rows: &[Left]) -> Vec<&str> {
    rows.iter().map(|row| row.name.as_str()).collect()
}

#[test]
fn the_manager_that_an_agent_starts_in_a_commands_call_is_its_own_and_the_commands_program_is_the_row() {
    let mut watch = after_one_command();
    let procs = the_tree(Some(("sleep", 7)));
    for at in [11, 13, 15] {
        watch.look(&look_at(at, &procs, OWN));
    }
    assert_eq!(names(&watch.rows(secs(15))), ["sleep"], "the program of the command is the row, by its own name, and the manager is none");
    assert!(watch.any());
    // The command ends by itself and the manager stays: nothing is left, and the Thread may be let go to sleep.
    let procs = the_tree(None);
    for at in [20, 30, 60, 120] {
        watch.look(&look_at(at, &procs, OWN));
        assert!(watch.rows(secs(at)).is_empty(), "at {at}: {:?}", watch.rows(secs(at)));
        assert!(!watch.any(), "at {at}");
    }
}

#[test]
fn without_its_name_the_same_manager_is_what_the_command_left_and_stays_a_row_after_the_command_ended() {
    // The fact that was seen, kept as the control of the test above: a card that names nothing leaves the time alone to tell a program that a command left from the agent's own.
    let mut watch = after_one_command();
    let procs = the_tree(Some(("sleep", 7)));
    for at in [11, 13, 15] {
        watch.look(&look_at(at, &procs, &[]));
    }
    assert_eq!(names(&watch.rows(secs(15))), ["opencode-pty"], "one row for a program and none for what runs under it");
    let procs = the_tree(None);
    watch.look(&look_at(60, &procs, &[]));
    assert_eq!(names(&watch.rows(secs(60))), ["opencode-pty"]);
    assert!(watch.any());
}

#[test]
fn a_server_that_a_command_started_under_the_manager_is_still_what_the_command_left() {
    let mut watch = after_one_command();
    let procs = the_tree(Some(("npm run dev", 7)));
    for at in [11, 13, 15, 60, 300] {
        watch.look(&look_at(at, &procs, OWN));
        let rows = watch.rows(secs(at));
        if at >= 13 {
            assert_eq!(names(&rows), ["npm run dev"], "at {at}: the server is listed, with its own Stop, and the manager is not");
            assert!(watch.any(), "at {at}");
        }
    }
}

#[test]
fn the_manager_is_listed_as_the_agents_own_once_it_has_stayed_with_no_stop_and_nothing_kept_awake() {
    let mut watch = after_one_command();
    let procs = [seen(102, 1, 6, "opencode-pty")];
    for at in [11, 20] {
        watch.look(&look_at(at, &procs, OWN));
        assert!(watch.own_rows().is_empty(), "at {at}: not yet seen to stay");
    }
    watch.look(&look_at(27, &procs, OWN));
    let own = watch.own_rows();
    assert_eq!(names(&own), ["opencode-pty"]);
    assert_eq!(own[0].stop, StopState::Running);
    assert!(watch.rows(secs(27)).is_empty());
    assert!(!watch.any());
}

#[test]
fn a_name_is_matched_whole_in_any_case_and_without_the_exe_that_windows_puts_after_a_program() {
    assert!(is_named_in("opencode-pty", OWN));
    assert!(is_named_in("OpenCode-PTY.exe", OWN));
    assert!(is_named_in("opencode-pty.EXE", OWN));
    assert!(!is_named_in("opencode-pty-extra", OWN));
    assert!(!is_named_in("opencode", OWN));
    assert!(!is_named_in("opencode-pty", &[]));
    assert!(!is_named_in("", OWN));
}
