//! Which lines the summary of a history makes (`summary_lines`), and what numbers are in them: a line is made only for what there is to say, a time that is not known is not a number, and what no
//! line of the history records is said as that and not as a zero. The tests ask for the lines and the numbers in them, and pin no word of the window.

use super::summary::summary_lines;
use crate::runs::summary::{Period, Summary};
use crate::runs::{Run, Status};

const NOW: i64 = 1_800_000_000;

fn run(id: u64, status: Status, took: Option<i64>, note: Option<&str>) -> Run {
    let started = NOW - 3600 + id as i64 * 60;
    Run {
        id,
        schedule: "night".to_string(),
        started,
        finished: took.map(|took| started + took),
        status,
        why: "schedule".to_string(),
        seats: Vec::new(),
        note: note.map(str::to_string),
        read: true,
        finding: None,
        spent: None,
    }
}

fn lines(history: &[Run], period: Period) -> Vec<String> {
    summary_lines(&Summary::of(history, "night", period, NOW))
}

#[test]
fn a_period_in_which_nothing_happened_has_one_line_and_all_of_the_history_has_none() {
    assert_eq!(lines(&[], Period::Week).len(), 1);
    assert!(lines(&[], Period::All).is_empty());
    let old = [Run { started: NOW - 90 * 86_400, finished: Some(NOW - 90 * 86_400 + 5), ..run(1, Status::Done, None, None) }];
    assert_eq!(lines(&old, Period::Month).len(), 1, "a run before the period is not in it");
    assert!(lines(&old, Period::All).len() > 1);
}

#[test]
fn a_line_is_made_only_for_what_there_is_to_say() {
    // Runs that said something and ended well: the count, the findings and the use, and nothing about failures or skips.
    let well = [run(1, Status::Done, Some(60), None), run(2, Status::Done, Some(90), None)];
    assert_eq!(lines(&well, Period::Week).len(), 3);
    // One failed because the provider did, and one was not made: a line each more.
    let more = [
        run(1, Status::Done, Some(60), None),
        run(2, Status::Failed, Some(1), Some("overloaded_error: Overloaded")),
        run(3, Status::Skipped, Some(0), Some("run 1 was still going")),
    ];
    assert_eq!(lines(&more, Period::Week).len(), 5);
    // A failure of its own is in the first line and says no more.
    let own = [run(1, Status::Failed, Some(1), Some("agent ended with code 1"))];
    assert_eq!(lines(&own, Period::Week).len(), 3);
}

#[test]
fn a_run_that_the_server_stopped_on_before_its_start_was_known_has_a_line_of_its_own_and_is_not_a_failure() {
    let well = run(1, Status::Done, Some(600), None);
    // Its line was written twenty hours ago and the server was found stopped twelve hours ago: the eight hours between are what a time of it would wrongly say.
    let lost = Run { started: NOW - 20 * 3600, finished: Some(NOW - 12 * 3600), ..run(2, Status::Failed, None, Some(crate::runs::STOPPED_BEFORE_SEAT)) };
    // It is not one of the runs that were made, and it is not one that failed: the first line counts one run that said, and no line says a failure.
    let said = lines(&[well.clone(), lost.clone()], Period::Week);
    let alone = lines(&[well.clone()], Period::Week);
    assert_eq!(said.len(), alone.len() + 1, "one line more, and no more: {said:?}");
    assert!(said[0].starts_with('1') && said[0] == alone[0], "{said:?}");
    assert!(said[1].contains('1') && said[1] != alone[1], "the line of its own comes after the count: {said:?}");
    // What the runs used is told of the runs that it is known of, and the eight hours between the line and the start of the server are no time that it took.
    let used = said.last().unwrap();
    assert!(used.contains(&crate::elapsed::took_secs(600)) && !used.contains(&crate::elapsed::took_secs(8 * 3600)), "{used}");
    assert!(used.contains('1') && used.contains('2'), "the time is known for 1 of 2 runs, for it may have started an agent: {used}");
    // Alone in a period it is not nothing: the period does not say that no run was made and stop there.
    let only = lines(&[lost.clone()], Period::Week);
    assert!(only.len() >= 2 && only[0] != lines(&[], Period::Week)[0], "{only:?}");
    assert!(!Summary::of(&[lost], "night", Period::Week, NOW).is_empty());
}

#[test]
fn a_history_that_is_full_says_that_it_may_hold_less_than_happened() {
    let full: Vec<Run> = (1..=crate::runs::MOST_RUNS as u64).map(|id| run(id, Status::Done, Some(1), None)).collect();
    let shown = lines(&full, Period::Week);
    let short = lines(&full[1..], Period::Week);
    assert_eq!(shown.len(), short.len() + 1);
    assert!(shown.last().is_some_and(|line| line.contains(&crate::runs::MOST_RUNS.to_string())));
}

#[test]
fn a_full_history_whose_runs_ended_after_now_says_that_it_may_hold_less_and_tells_no_time_of_them() {
    // A clock that was ahead wrote the ends and has been put back: every run began before now and ended after it, so the time of none of them has gone by.
    let ahead = |id: u64| Run { started: NOW - id as i64, finished: Some(NOW + 3600), ..run(id, Status::Done, None, None) };
    let full: Vec<Run> = (1..=crate::runs::MOST_RUNS as u64).map(ahead).collect();
    let shown = lines(&full, Period::Week);
    assert_eq!(shown.len(), lines(&full[1..], Period::Week).len() + 1);
    assert!(shown.last().is_some_and(|line| line.contains(&crate::runs::MOST_RUNS.to_string())));
    // The use before it is the one of a time that is known of no run: the only digits in it are the count of the runs.
    let used = &shown[shown.len() - 2];
    assert_eq!(used.chars().filter(char::is_ascii_digit).collect::<String>(), crate::runs::MOST_RUNS.to_string(), "{used}");
    // All of the history tells the times as they were written, and the same warning.
    let all = lines(&full, Period::All);
    let written: i64 = (1..=crate::runs::MOST_RUNS as i64).map(|id| 3600 + id).sum();
    assert!(all[all.len() - 2].contains(&crate::elapsed::took_secs(written)), "{all:?}");
    assert!(all.last().is_some_and(|line| line.contains(&crate::runs::MOST_RUNS.to_string())));
}

#[test]
fn the_first_line_has_the_count_of_runs_and_the_use_has_the_time_that_is_known_and_how_many_runs_it_is_known_of() {
    let history = [run(1, Status::Done, Some(600), None), run(2, Status::Done, None, None), run(3, Status::Quiet, Some(0), None)];
    let said = lines(&history, Period::Week);
    assert!(said[0].starts_with('3'), "{said:?}");
    let used = said.last().unwrap();
    assert!(used.contains(&crate::elapsed::took_secs(600)) && used.contains('1') && used.contains('2'), "the time, and 1 of 2 runs: {used}");
}

#[test]
fn a_time_that_is_known_of_no_run_is_no_number_and_tokens_and_cost_are_never_one() {
    let history = [run(1, Status::Running, None, None), run(2, Status::Done, None, None)];
    let used = lines(&history, Period::Week).pop().unwrap();
    // The only digit in it is the count of runs that the time is not known of.
    assert_eq!(used.chars().filter(char::is_ascii_digit).collect::<String>(), "2", "{used}");
}
