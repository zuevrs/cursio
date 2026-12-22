//! What the line of use says of tokens and cost: the sums that the agents recorded, and of how many runs they are told when it is not all of them. A part that no run recorded is not a number, and a zero that an
//! agent recorded is one. The tests ask for the numbers in the line and pin no word of the window.

use super::summary::summary_lines;
use crate::runs::summary::{Period, Summary};
use crate::runs::{Run, Spent, Status};

const NOW: i64 = 1_800_000_000;

fn run(id: u64, status: Status, spent: Option<Spent>) -> Run {
    let started = NOW - 3600 + id as i64 * 60;
    Run {
        id,
        schedule: "night".to_string(),
        started,
        finished: Some(started + 2),
        status,
        why: "schedule".to_string(),
        seats: Vec::new(),
        note: None,
        read: true,
        finding: None,
        spent,
    }
}

fn said(tokens: Option<u64>, cost_nanos: Option<u64>) -> Option<Spent> {
    Some(Spent { tokens, cost_nanos })
}

/// The line of use: the last of the lines of runs that all ended well, which have no line after it.
fn used(history: &[Run]) -> String {
    summary_lines(&Summary::of(history, "night", Period::Week, NOW)).pop().expect("a line of use")
}

#[test]
fn the_line_of_use_says_the_tokens_and_the_cost_that_the_agents_recorded() {
    let history = [run(1, Status::Done, said(Some(1_200), Some(310_000_000))), run(2, Status::Done, said(Some(300), Some(40_000_000)))];
    let line = used(&history);
    assert!(line.contains("1,500"), "{line}");
    assert!(line.contains("$0.35"), "{line}");
}

#[test]
fn a_part_that_only_some_of_the_runs_recorded_says_of_how_many_and_is_not_made_up_for_the_rest() {
    let mut history: Vec<Run> = (1..=7).map(|id| run(id, Status::Done, said(Some(1_000), None))).collect();
    history.extend((8..=12).map(|id| run(id, Status::Done, None)));
    let line = used(&history);
    assert!(line.contains("7,000") && line.contains("12"), "{line}");
    assert!(!line.contains("12,000"), "the sum of what was told is not carried over to the runs that told nothing: {line}");
}

#[test]
fn what_no_run_recorded_is_not_a_number_and_a_zero_that_an_agent_recorded_is_one() {
    let none = used(&[run(1, Status::Done, None), run(2, Status::Done, None)]);
    assert!(!none.contains('$') && !none.contains("0.00"), "nothing was recorded, and that is no zero: {none}");
    let zero = used(&[run(1, Status::Done, said(Some(0), Some(0))), run(2, Status::Done, said(Some(0), Some(0)))]);
    assert!(zero.contains("$0.00"), "the agents said that it cost nothing: {zero}");
    assert_ne!(none, zero);
}

#[test]
fn a_run_that_started_no_agent_is_not_counted_among_those_that_could_have_told() {
    let mut history: Vec<Run> = (1..=2).map(|id| run(id, Status::Done, said(Some(1_200), None))).collect();
    history.extend((3..=5).map(|id| run(id, Status::Skipped, None)));
    let line = summary_lines(&Summary::of(&history, "night", Period::Week, NOW)).into_iter().find(|line| line.contains("2,400")).expect("a line of tokens");
    assert!(!line.contains('5') && !line.contains('3'), "three runs were not made, and two of two are told: {line}");
}
