//! What the agents of the runs used, as the lines of the history hold it: the sum of tokens and of cost over a period, and of how many of the runs it is told. A run that recorded nothing is not a run
//! that used nothing, so it adds nothing and is not counted as told; a recorded zero is told. A run that was skipped, or whose check printed nothing, started no agent and is not one that it could
//! be told of. No agent, no file of one: lines of a history in memory.

use super::summary::{Period, Summary};
use super::*;

const NOW: i64 = 1_760_000_000;
const NAME: &str = "nightly";

/// A run of `NAME` that began `id` hours ago and, where it is over, took a minute.
fn run(id: u64, status: Status, spent: Option<Spent>) -> Run {
    let started = NOW - 3_600 * id as i64;
    Run {
        id,
        schedule: NAME.into(),
        started,
        finished: status.over().then_some(started + 60),
        status,
        why: "schedule".into(),
        seats: Vec::new(),
        note: None,
        read: false,
        finding: None,
        spent,
    }
}

fn spent(tokens: Option<u64>, cost_nanos: Option<u64>) -> Option<Spent> {
    Some(Spent { tokens, cost_nanos })
}

fn of(history: &[Run], period: Period) -> Summary {
    Summary::of(history, NAME, period, NOW)
}

#[test]
fn three_runs_with_a_known_a_missing_and_a_zero_cost_give_the_known_sum_and_how_many_of_them_say_it() {
    let history = [
        run(1, Status::Done, spent(Some(1_200), Some(310_000_000))),
        run(2, Status::Done, None),
        run(3, Status::Done, spent(Some(0), Some(0))),
    ];
    let usage = of(&history, Period::All).usage;
    assert_eq!((usage.tokens.total, usage.tokens.covered, usage.tokens.of), (Some(1_200), 2, 3));
    assert_eq!((usage.cost.total, usage.cost.covered, usage.cost.of), (Some(310_000_000), 2, 3));
    assert!(!usage.cost.is_whole(), "one run of the three told nothing");
}

#[test]
fn a_recorded_zero_is_a_sum_of_zero_and_nothing_recorded_is_no_sum() {
    let zero = of(&[run(1, Status::Done, spent(Some(0), Some(0)))], Period::All).usage;
    assert_eq!((zero.tokens.total, zero.cost.total), (Some(0), Some(0)), "the agent said that it used none");
    assert!(zero.tokens.is_whole() && zero.cost.is_whole());
    let none = of(&[run(1, Status::Done, None)], Period::All).usage;
    assert_eq!((none.tokens.total, none.cost.total), (None, None), "nobody said: it is not a zero");
    assert_eq!((none.tokens.covered, none.tokens.of, none.cost.covered, none.cost.of), (0, 1, 0, 1));
}

#[test]
fn a_run_that_failed_has_used_what_it_used_and_one_that_goes_on_is_not_yet_told() {
    let mut failed = run(1, Status::Failed, spent(Some(500), None));
    failed.note = Some("ended with code 2".into());
    let history = [failed, run(2, Status::Running, None), run(3, Status::TimedOut, spent(Some(70), Some(2_000_000)))];
    let usage = of(&history, Period::All).usage;
    assert_eq!((usage.tokens.total, usage.tokens.covered, usage.tokens.of), (Some(570), 2, 3), "the failed and the timed out count; the one that goes on is waited for");
    assert_eq!((usage.cost.total, usage.cost.covered, usage.cost.of), (Some(2_000_000), 1, 3), "a part that one run did not say is not made up for it");
}

#[test]
fn a_run_that_was_skipped_or_was_quiet_started_no_agent_and_is_not_one_that_it_could_be_told_of() {
    let skipped = run(2, Status::Skipped, None);
    let quiet = run(3, Status::Quiet, None);
    // Whatever a line of such a run says, it started nothing: it is no run of the sum.
    let odd = run(4, Status::Skipped, spent(Some(9_999), Some(9_999)));
    let history = [run(1, Status::Done, spent(Some(40), Some(1_000))), skipped, quiet, odd];
    let usage = of(&history, Period::All).usage;
    assert_eq!((usage.tokens.total, usage.tokens.covered, usage.tokens.of), (Some(40), 1, 1));
    assert_eq!((usage.cost.total, usage.cost.covered, usage.cost.of), (Some(1_000), 1, 1));
}

#[test]
fn only_the_runs_of_the_period_are_summed() {
    let history = [run(1, Status::Done, spent(Some(10), None)), run(30, Status::Done, spent(Some(1_000), None))];
    let day = of(&history, Period::Day).usage;
    assert_eq!((day.tokens.total, day.tokens.covered, day.tokens.of), (Some(10), 1, 1), "the run of thirty hours ago is not of the day");
    let all = of(&history, Period::All).usage;
    assert_eq!((all.tokens.total, all.tokens.covered, all.tokens.of), (Some(1_010), 2, 2));
}

#[test]
fn a_part_that_one_run_said_and_another_did_not_is_summed_apart() {
    let history = [run(1, Status::Done, spent(Some(10), None)), run(2, Status::Done, spent(None, Some(5)))];
    let usage = of(&history, Period::All).usage;
    assert_eq!((usage.tokens.total, usage.tokens.covered, usage.tokens.of), (Some(10), 1, 2));
    assert_eq!((usage.cost.total, usage.cost.covered, usage.cost.of), (Some(5), 1, 2));
}

#[test]
fn the_last_line_of_a_run_is_the_one_that_is_summed() {
    // A line is written again for each change of a run; what the first said is not added to what the last says.
    let history = [run(1, Status::Running, None), run(1, Status::Done, spent(Some(30), None))];
    let usage = of(&history, Period::All).usage;
    assert_eq!((usage.tokens.total, usage.tokens.covered, usage.tokens.of), (Some(30), 1, 1));
}

#[test]
fn a_line_from_before_the_key_is_read_as_not_recorded_and_the_key_is_written_only_where_there_is_something() {
    let older = r#"{"id":4,"schedule":"nightly","started":100,"finished":160,"status":"done","why":"schedule"}"#;
    let read: Run = serde_json::from_str(older).unwrap();
    assert_eq!(read.spent, None, "a line that this build did not write has no word of it");
    assert!(!serde_json::to_string(&read).unwrap().contains("spent"), "a run that records none is written as it always was");

    let told = Run { spent: spent(Some(0), None), ..read.clone() };
    let line = serde_json::to_string(&told).unwrap();
    assert!(line.contains(r#""spent":{"tokens":0}"#), "{line}");
    let back: Run = serde_json::from_str(&line).unwrap();
    assert_eq!(back.spent, spent(Some(0), None), "a zero comes back as a zero and the part that was not said as none");
}
