//! What the popover of the bar lists of the runs whose free check said nothing (quiet runs): one for each Automation, while it is the newest run of that Automation, in the grey of a line that
//! asks nothing of the person. The page of the Automation in the settings keeps every one of them.

use super::*;

fn run(id: u64, schedule: &str, status: Status) -> Run {
    Run {
        id,
        schedule: schedule.to_string(),
        started: id as i64 * 10,
        finished: status.over().then_some(id as i64 * 10 + 1),
        status,
        why: "schedule".to_string(),
        seats: Vec::new(),
        note: None,
        read: true,
        finding: None,
        spent: None,
    }
}

/// The numbers of the runs that the list has, newest first.
fn listed(history: &[Run]) -> Vec<u64> {
    recent(history, 10_000, 20).into_iter().map(|one| one.id).collect()
}

#[test]
fn a_quiet_run_is_listed_once_for_its_automation_and_only_while_it_is_the_newest() {
    use Status::{Done, Failed, Quiet};
    let history = vec![run(1, "a", Done), run(2, "a", Quiet), run(3, "a", Quiet), run(4, "b", Quiet), run(5, "b", Failed), run(6, "a", Quiet)];
    // `a` was quiet three times after it was done: the newest of them is told, and the two before it are not. `b` was quiet and then failed: the failure is what it did last.
    assert_eq!(listed(&history), [6, 5, 1]);
    let only = vec![run(1, "a", Quiet), run(2, "a", Quiet), run(3, "a", Quiet)];
    assert_eq!(listed(&only), [3]);
    let told = recent(&only, 10_000, 20);
    assert_eq!(told[0].went, Went::Quiet, "a quiet run is the grey line, as a run that was skipped is");
    // The count is of what is listed: what was left out does not take the place of a run that matters.
    let many: Vec<Run> = (1..=30).map(|id| run(id, "a", Quiet)).chain([run(31, "b", Done)]).collect();
    assert_eq!(recent(&many, 10_000, 3).iter().map(|one| one.id).collect::<Vec<_>>(), [31, 30], "two lines, not a dozen of the same");
}

#[test]
fn the_line_of_the_guard_is_listed_and_is_not_the_newest_run_of_the_automation() {
    let off = Run { why: runs::GUARD.into(), ..run(2, "a", Status::Skipped) };
    let history = vec![run(1, "a", Status::Quiet), off];
    assert_eq!(listed(&history), [2, 1], "the line of the guard is no run, so the quiet one before it is still the newest");
}
