//! What is ONE row of the list of what an agent left running: a command, however many programs it started (`du | sort | head` is one row and not three), and
//! what a Stop of the row ends. The model as data, with the looks made up.

use super::*;

fn secs(n: u64) -> Duration {
    Duration::from_secs(n)
}

/// The system's clock is this many seconds ahead of the engine's at the first moment, so that a start is `EPOCH` and the engine second.
const EPOCH: u64 = 5_000_000;

fn seen(pid: i32, ppid: i32, started_at: u64, name: &str) -> Seen {
    Seen { pid, ppid, started: EPOCH + started_at, name: name.to_string(), folder: Some("/work/web".to_string()), tail: Vec::new() }
}

fn look_at<'a>(at: u64, seen: &'a [Seen]) -> Look<'a> {
    Look { at: secs(at), unix: EPOCH + at, seen, panes: &[], own: &[] }
}

/// A watch that ran one command from second 10 to second 12 and has looked twice at `procs`, at 13 and 15.
fn after_one_command(procs: &[Seen]) -> Watch {
    let mut watch = Watch::default();
    watch.began("c1", secs(10));
    watch.ended("c1", secs(12));
    watch.look(&look_at(13, procs));
    watch.look(&look_at(15, procs));
    watch
}

fn names(watch: &Watch, at: u64) -> Vec<String> {
    watch.rows(secs(at)).into_iter().map(|left| left.name).collect()
}

#[test]
fn the_stages_of_a_pipeline_are_one_row_named_by_all_of_them() {
    let procs = [seen(500, 1, 11, "zsh"), seen(501, 500, 11, "du"), seen(502, 500, 11, "sort"), seen(503, 500, 11, "head")];
    let watch = after_one_command(&procs);
    let rows = watch.rows(secs(15));
    assert_eq!(rows.len(), 1, "one command is one row: {rows:?}");
    assert_eq!((rows[0].pid, rows[0].name.as_str(), rows[0].since), (501, "du | sort | head", EPOCH + 11));
    assert!(watch.any());
}

#[test]
fn programs_that_lost_their_parent_together_are_one_row_too() {
    // The shell that began `tail -f log | grep ERROR &` has ended: both stages have a parent that is not there, and began in the same second.
    let procs = [seen(601, 1, 11, "tail"), seen(602, 1, 11, "grep")];
    let watch = after_one_command(&procs);
    assert_eq!(names(&watch, 15), ["tail | grep"]);
}

#[test]
fn what_began_in_another_second_or_under_another_parent_is_another_command() {
    let procs = [
        seen(700, 1, 11, "zsh"),
        seen(701, 700, 11, "vite"),
        seen(702, 700, 12, "cargo watch"),
        seen(710, 1, 11, "zsh"),
        seen(711, 710, 11, "tail"),
    ];
    let watch = after_one_command(&procs);
    assert_eq!(names(&watch, 15), ["vite", "tail", "cargo watch"], "three commands, oldest first and by number among the same second");
}

#[test]
fn the_same_program_one_after_another_is_said_once_with_how_many() {
    let procs = [seen(800, 1, 11, "sleep"), seen(801, 1, 11, "sleep"), seen(802, 1, 11, "sleep"), seen(803, 1, 11, "tail"), seen(804, 1, 11, "sleep")];
    let watch = after_one_command(&procs);
    assert_eq!(names(&watch, 15), ["sleep \u{d7}3 | tail | sleep"]);
}

#[test]
fn a_stop_of_a_row_reaches_the_other_programs_of_its_command_and_all_that_runs_under_them() {
    let procs = [
        seen(500, 1, 11, "zsh"),
        seen(501, 500, 11, "du"),
        seen(502, 500, 11, "sort"),
        seen(503, 502, 12, "gzip"),
        seen(504, 503, 12, "pigz"),
        seen(900, 1, 11, "vite"),
    ];
    let mut watch = after_one_command(&procs);
    assert_eq!(names(&watch, 15), ["du | sort", "vite"]);
    assert_eq!(watch.stop(502, secs(16)), None, "the row is listed by its first program: a program that is only under it is never touched");
    let stop = watch.stop(501, secs(16)).expect("the first press asks");
    assert_eq!((stop.pid, stop.started, stop.hard), (501, EPOCH + 11, false));
    assert_eq!(stop.also, [(502, EPOCH + 11), (503, EPOCH + 12), (504, EPOCH + 12)], "the other stage and what runs under it, and nothing of the other row");
    let rows = watch.rows(secs(17));
    assert_eq!((rows[0].stop.clone(), rows[1].stop.clone()), (StopState::Asked, StopState::Running), "the other row was not asked");
}

#[test]
fn a_row_whose_first_program_has_ended_is_still_the_row_that_was_stopped() {
    let procs = [seen(501, 500, 11, "du"), seen(502, 500, 11, "sort")];
    let mut watch = after_one_command(&procs);
    assert_eq!(names(&watch, 15), ["du | sort"]);
    let stop = watch.stop(501, secs(16)).expect("the first press asks");
    assert_eq!(stop.also, [(502, EPOCH + 11)]);
    // `du` is gone and `sort` has not heard of it yet: what is left is the same command, and not a row that nobody asked to end.
    let rest = [seen(502, 500, 11, "sort")];
    watch.look(&look_at(17, &rest));
    let rows = watch.rows(secs(17));
    assert_eq!((rows.len(), rows[0].pid, rows[0].name.as_str()), (1, 502, "sort"));
    assert_eq!(rows[0].stop, StopState::Asked);
    assert_eq!(watch.rows(secs(21))[0].stop, StopState::Stuck, "still there after the wait");
    let second = watch.stop(502, secs(21)).expect("the second press, after the wait, ends it with no asking");
    assert!(second.hard);
    watch.look(&look_at(23, &[]));
    assert!(watch.rows(secs(23)).is_empty(), "and the row is gone when all of it is");
}

#[test]
fn a_stop_that_could_not_be_sent_is_said_by_the_row_that_is_left() {
    let procs = [seen(501, 500, 11, "du"), seen(502, 500, 11, "sort")];
    let mut watch = after_one_command(&procs);
    watch.stop(501, secs(16)).expect("the first press asks");
    watch.failed(501, "not allowed".to_string());
    let rest = [seen(502, 500, 11, "sort")];
    watch.look(&look_at(17, &rest));
    assert_eq!(watch.rows(secs(17))[0].stop, StopState::Failed { why: "not allowed".to_string() });
}

#[test]
fn the_agents_own_machinery_is_counted_program_by_program() {
    let mut watch = Watch::default();
    watch.began("c1", secs(10));
    watch.ended("c1", secs(12));
    let helpers = [seen(100, 1, 1, "node_repl"), seen(101, 1, 1, "mcp-server")];
    for at in [13, 29] {
        watch.look(&look_at(at, &helpers));
    }
    let own = watch.own_rows();
    assert_eq!(own.iter().map(|row| row.name.as_str()).collect::<Vec<_>>(), ["node_repl", "mcp-server"], "no Stop is offered for them, and nothing is joined");
    assert!(watch.rows(secs(29)).is_empty());
}
