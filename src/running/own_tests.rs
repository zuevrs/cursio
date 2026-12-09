//! What began outside every command (b2648): a command's own children are what it LEFT (`tests.rs`), and what no command began and that stays is
//! the agent's own machinery (its runner of scripts, the servers of its plugins). The watch keeps it apart, as rows that no Stop reaches and that
//! keep nothing awake; the model as data, with the looks made up.

use super::*;

fn secs(n: u64) -> Duration {
    Duration::from_secs(n)
}

/// The system's clock is this many seconds ahead of the engine's at the first moment, so that a start is `EPOCH` and the engine second.
const EPOCH: u64 = 3_000_000;

fn seen(pid: i32, ppid: i32, started_at: u64, name: &str) -> Seen {
    Seen { pid, ppid, started: EPOCH + started_at, name: name.to_string(), folder: Some("/work/web".to_string()), tail: vec!["ready".to_string()] }
}

fn look_at<'a>(at: u64, seen: &'a [Seen]) -> Look<'a> {
    Look { at: secs(at), unix: EPOCH + at, seen, panes: &[], own: &[] }
}

/// A watch that ran one command from second 10 to second 12, and nothing else.
fn after_one_command() -> Watch {
    let mut watch = Watch::default();
    watch.began("c1", secs(10));
    watch.ended("c1", secs(12));
    watch
}

/// Looks at `procs` at each of the engine seconds in `at`.
fn looks(watch: &mut Watch, procs: &[Seen], at: &[u64]) {
    for &second in at {
        watch.look(&look_at(second, procs));
    }
}

#[test]
fn what_began_before_any_command_is_the_agents_own_once_it_has_stayed_and_a_tools_passing_child_is_not() {
    let mut watch = after_one_command();
    let helper = seen(100, 1, 1, "node_repl");
    looks(&mut watch, std::slice::from_ref(&helper), &[13, 15, 20]);
    assert!(watch.own_rows().is_empty(), "seen for seven seconds only: a search or a status that a tool ran ends within moments and is no helper");
    looks(&mut watch, std::slice::from_ref(&helper), &[29]);
    let own = watch.own_rows();
    assert_eq!(own.len(), 1, "{own:?}");
    assert_eq!((own[0].pid, own[0].name.as_str(), own[0].since), (100, "node_repl", EPOCH + 1));
    assert!(watch.rows(secs(29)).is_empty(), "and it is no program that a command left");
    assert!(!watch.any(), "nor anything that keeps the Thread awake");
}

#[test]
fn what_began_between_two_commands_is_the_agents_own_too_and_a_command_after_it_does_not_take_it() {
    let mut watch = after_one_command();
    let between = seen(101, 1, 20, "context7-mcp");
    looks(&mut watch, std::slice::from_ref(&between), &[21, 25, 37]);
    assert_eq!(watch.own_rows().iter().map(|row| row.pid).collect::<Vec<_>>(), [101]);
    assert!(watch.rows(secs(37)).is_empty());
    // A second command runs and ends: the helper began before it, and stays the agent's own.
    watch.began("c2", secs(40));
    watch.ended("c2", secs(41));
    looks(&mut watch, std::slice::from_ref(&between), &[45, 60]);
    assert_eq!(watch.own_rows().iter().map(|row| row.pid).collect::<Vec<_>>(), [101]);
    assert!(watch.rows(secs(60)).is_empty(), "a command that came after it did not start it");
}

#[test]
fn what_a_command_that_is_still_going_started_is_neither_until_it_ends_and_then_it_is_what_the_command_left() {
    let mut watch = Watch::default();
    watch.began("c1", secs(10));
    let build = seen(300, 1, 11, "cargo watch");
    looks(&mut watch, std::slice::from_ref(&build), &[13, 20, 30, 40]);
    assert!(watch.own_rows().is_empty(), "a program that began inside a command that has not ended is that command's to leave, not the agent's own");
    assert!(watch.rows(secs(40)).is_empty());
    watch.ended("c1", secs(41));
    looks(&mut watch, std::slice::from_ref(&build), &[42, 44]);
    assert!(watch.own_rows().is_empty(), "and when the command ends it is the program that it left");
    assert_eq!(watch.rows(secs(44)).iter().map(|row| row.pid).collect::<Vec<_>>(), [300]);
}

#[test]
fn what_runs_under_a_program_that_a_command_left_is_that_programs_and_not_the_agents_own() {
    let mut watch = after_one_command();
    // The server began inside the command; its child process began a minute later, when no command ran.
    let (server, child) = (seen(200, 1, 11, "npm run dev"), seen(201, 200, 70, "esbuild"));
    looks(&mut watch, std::slice::from_ref(&server), &[13, 15]);
    looks(&mut watch, &[server.clone(), child.clone()], &[71, 75, 90]);
    assert_eq!(watch.rows(secs(90)).iter().map(|row| row.pid).collect::<Vec<_>>(), [200]);
    assert!(watch.own_rows().is_empty(), "a child process of a dev server is part of the server, whoever's clock it began on");
}

#[test]
fn a_helper_and_what_runs_under_it_are_one_row_of_the_agents_own() {
    let mut watch = after_one_command();
    let procs = [seen(100, 1, 1, "claude"), seen(101, 100, 2, "node"), seen(102, 101, 5, "python3 ipykernel_launcher")];
    looks(&mut watch, &procs, &[13, 14, 30]);
    assert_eq!(watch.own_rows().iter().map(|row| row.pid).collect::<Vec<_>>(), [100], "the one that the others stand under, as a server is one row with its child processes");
}

#[test]
fn a_helper_that_ends_leaves_the_list_and_a_number_given_to_another_program_starts_over() {
    let mut watch = after_one_command();
    let helper = seen(100, 1, 1, "node_repl");
    looks(&mut watch, std::slice::from_ref(&helper), &[13, 30]);
    assert_eq!(watch.own_rows().len(), 1);
    looks(&mut watch, &[], &[32]);
    assert!(watch.own_rows().is_empty(), "it ended: it is gone from the list at the next look");
    // The number is given to another program, which began at second 33: it is not the helper, and has to stay on its own.
    let other = seen(100, 1, 33, "rg");
    looks(&mut watch, std::slice::from_ref(&other), &[34, 36]);
    assert!(watch.own_rows().is_empty(), "a number that was the helper's is a new program when it began at another second");
}

#[test]
fn the_agents_own_hold_no_stop_no_lines_of_output_and_no_folder() {
    let mut watch = after_one_command();
    let helper = seen(100, 1, 1, "node_repl");
    looks(&mut watch, std::slice::from_ref(&helper), &[13, 30]);
    assert_eq!(watch.stop(100, secs(30)), None, "a press for a helper's number touches nothing: the agent's own is not offered, and is not stopped");
    let own = watch.own_rows();
    assert_eq!((own[0].tail.as_slice(), own[0].folder.as_deref(), &own[0].stop), (&[][..], None, &StopState::Running), "the window is told a name and a time and no more of it: {own:?}");
}

#[test]
fn a_program_of_a_pane_is_not_the_agents_own() {
    let mut watch = after_one_command();
    let procs = [seen(500, 1, 1, "vim"), seen(501, 500, 2, "node_repl")];
    watch.look(&Look { at: secs(13), unix: EPOCH + 13, seen: &procs, panes: &[500], own: &[] });
    watch.look(&Look { at: secs(40), unix: EPOCH + 40, seen: &procs, panes: &[500], own: &[] });
    assert!(watch.own_rows().is_empty(), "a pane's program is in the rail already, and what runs under it is its own");
}

#[test]
fn a_crowd_of_helpers_is_the_most_that_a_thread_lists_and_in_the_order_they_began() {
    let mut watch = after_one_command();
    let procs: Vec<Seen> = (0..40).map(|n| seen(1000 + (39 - n), 1, 1 + u64::try_from(39 - n).unwrap() % 8, &format!("helper-{n}"))).collect();
    looks(&mut watch, &procs, &[13, 30]);
    let own = watch.own_rows();
    assert_eq!(own.len(), MOST_ROWS, "forty helpers are not forty rows");
    assert!(own.windows(2).all(|pair| (pair[0].since, pair[0].pid) <= (pair[1].since, pair[1].pid)), "oldest first, as the tray lists what a command left");
}
