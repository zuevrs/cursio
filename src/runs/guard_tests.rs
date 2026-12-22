//! What the guard asks of the history: how many runs of an Automation failed one after another (`failures_in_a_row`), whether the Automation stands switched off (`guarded`), and
//! which line is the last run of one (`last_run`: the guard's own line is no run). The histories are tables, oldest first. And what a quiet run (one whose free check printed nothing)
//! is to them: it ends the count like a good run, it is never news, and it is the first thing that a full history forgets.

use super::*;

fn line(id: u64, schedule: &str, status: Status) -> Run {
    Run {
        id,
        schedule: schedule.into(),
        started: id as i64 * 100,
        finished: status.over().then_some(id as i64 * 100 + 5),
        status,
        why: "schedule".into(),
        seats: Vec::new(),
        note: None,
        read: true,
        finding: None,
        spent: None,
    }
}

/// The line that the guard writes when it switches `schedule` off.
fn switched_off(id: u64, schedule: &str) -> Run {
    Run { why: GUARD.into(), ..line(id, schedule, Status::Skipped) }
}

/// A history of `statuses` of one Automation, oldest first, from run 1.
fn history_of(schedule: &str, statuses: &[Status]) -> Vec<Run> {
    statuses.iter().enumerate().map(|(at, status)| line(at as u64 + 1, schedule, *status)).collect()
}

#[test]
fn failures_are_counted_back_from_the_newest_run_to_the_first_that_did_not_fail() {
    use Status::{Done, Failed, NeedsYou, Running, Skipped, TimedOut};
    let table: [(&[Status], usize); 10] = [
        (&[], 0),
        (&[Failed], 1),
        (&[Done], 0),
        (&[Done, Failed, Failed], 2),
        (&[Failed, Failed, Done, Failed], 1),
        (&[Failed, TimedOut, Failed], 3),
        (&[Failed, Failed, Skipped, Failed], 3),
        (&[Failed, Failed, Running], 2),
        (&[Failed, NeedsYou], 1),
        (&[Failed, Failed, Failed, Failed], 4),
    ];
    for (statuses, want) in table {
        assert_eq!(failures_in_a_row(&history_of("tests", statuses), "tests"), want, "{statuses:?}");
    }
}

#[test]
fn the_count_begins_again_after_the_line_of_the_guard_and_that_line_is_how_it_stands_while_it_is_the_newest() {
    use Status::{Done, Failed};
    let mut history = history_of("tests", &[Failed, Failed, Failed]);
    assert_eq!(failures_in_a_row(&history, "tests"), 3);
    assert!(guarded(&history, "tests").is_none(), "no line of the guard yet");
    history.push(switched_off(4, "tests"));
    assert_eq!(failures_in_a_row(&history, "tests"), 0, "what failed before the switch-off is not counted again");
    assert_eq!(guarded(&history, "tests").map(|run| run.id), Some(4));
    assert!(guarded(&history, "other").is_none(), "it is the line of that Automation");
    assert_eq!(last_run(&history, "tests").map(|run| run.id), Some(3), "the line of the guard is no run");
    // Switched on again, it fails once: that is one, and the line is no longer how it stands.
    history.push(line(5, "tests", Failed));
    assert_eq!(failures_in_a_row(&history, "tests"), 1);
    assert!(guarded(&history, "tests").is_none(), "a run after the line says that it was switched on again");
    // What another Automation did is not mixed in, and a history that is not in the order of the ids is read by the ids.
    history.push(line(6, "other", Done));
    history.reverse();
    assert_eq!(failures_in_a_row(&history, "tests"), 1);
    assert_eq!(last_run(&history, "tests").map(|run| run.id), Some(5));
    assert!(last_run(&history, "nobody").is_none());
}

#[test]
fn a_quiet_run_ends_the_count_as_a_good_one_does_and_is_never_news() {
    use Status::{Failed, Quiet, Running};
    let table: [(&[Status], usize); 5] = [
        (&[Failed, Failed, Quiet], 0),
        (&[Failed, Failed, Quiet, Failed], 1),
        (&[Quiet, Failed, Failed], 2),
        (&[Failed, Failed, Failed, Quiet, Running], 0),
        (&[Quiet, Quiet], 0),
    ];
    for (statuses, want) in table {
        assert_eq!(failures_in_a_row(&history_of("tests", statuses), "tests"), want, "{statuses:?}");
    }
    let unread = Run { read: false, ..line(1, "tests", Quiet) };
    assert!(!is_news(&unread), "a check that had nothing to say has nothing to tell");
    assert!(inbox(&[unread]).is_empty());
    assert!(Quiet.over(), "nothing more happens to it");
    assert_eq!(Quiet.word(), "quiet");
}

#[test]
fn a_history_over_its_size_forgets_the_quiet_runs_first_and_then_the_oldest() {
    use Status::{Done, Failed, Quiet};
    let build = |statuses: Vec<Status>| -> Vec<Run> { statuses.iter().enumerate().map(|(at, status)| line(at as u64 + 1, "tests", *status)).collect() };
    // Three over, and three quiet runs among them wherever they stand: those go and the rest stays whole.
    let mut statuses = vec![Done; MOST_RUNS + 3];
    for at in [5, 10, MOST_RUNS] {
        statuses[at] = Quiet;
    }
    let mut runs = build(statuses);
    forget_oldest(&mut runs);
    assert_eq!(runs.len(), MOST_RUNS);
    assert!(runs.iter().all(|run| run.status == Done));
    // Fewer quiet ones than the excess: they go, and the oldest of the others make up the rest.
    let mut statuses = vec![Failed; MOST_RUNS + 4];
    statuses[7] = Quiet;
    let mut runs = build(statuses);
    forget_oldest(&mut runs);
    assert_eq!((runs.len(), runs[0].id), (MOST_RUNS, 4));
    assert!(runs.iter().all(|run| run.status == Failed));
    // More quiet ones than the excess: only the oldest of them go.
    let mut statuses = vec![Done; MOST_RUNS + 1];
    statuses[3] = Quiet;
    statuses[4] = Quiet;
    let mut runs = build(statuses);
    forget_oldest(&mut runs);
    assert_eq!(runs.len(), MOST_RUNS);
    assert!(runs.iter().all(|run| run.id != 4), "the oldest quiet run went");
    assert!(runs.iter().any(|run| run.id == 5 && run.status == Quiet), "the newer one stays");
    // A history that is not over its size is left as it is.
    let mut runs = build(vec![Quiet, Done, Quiet]);
    forget_oldest(&mut runs);
    assert_eq!(runs.len(), 3);
}

#[test]
fn the_file_is_read_with_the_quiet_runs_forgotten_first() {
    let path = crate::testkit::scratch::fresh("runs-quiet-first").join("history.jsonl");
    for id in 1..=(MOST_RUNS as u64 + 2) {
        let status = if id == 3 || id == 4 { Status::Quiet } else { Status::Failed };
        record(&path, &line(id, "tests", status)).unwrap();
    }
    let kept = load(&path);
    assert_eq!(kept.len(), MOST_RUNS);
    assert_eq!(kept.first().map(|run| run.id), Some(1), "the oldest run that mattered is still there");
    assert!(kept.iter().all(|run| run.status == Status::Failed));
}
