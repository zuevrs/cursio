//! What started a pane (`started_by`): the run that began it, found by the pane's number and its name together, and the newest such run.

use super::*;

fn run(id: u64, why: &str, seats: Vec<Seat>) -> Run {
    Run { id, schedule: "nightly".to_string(), started: 1_760_000_000, finished: None, status: Status::Running, why: why.to_string(), seats, note: None, read: false, finding: None, spent: None }
}

fn seat(pane: u32, name: &str, machine: Option<&str>) -> Seat {
    Seat { pane, name: name.to_string(), machine: machine.map(str::to_string), watch: true }
}

/// What started the run that began the pane (`Run::why`), as the window reads it from the run `began_by` finds.
fn started_by(history: &[Run], pane: u32, name: &str, machine: Option<&str>) -> Option<String> {
    began_by(history, pane, name, machine).map(|run| run.why.clone())
}

#[test]
fn the_run_that_began_a_pane_says_what_started_it() {
    let history = [run(1, "schedule", vec![seat(1_048_580, "nightly-1/run", None)]), run(2, "file_changed", vec![seat(1_048_581, "nightly-2/run", None)])];
    assert_eq!(started_by(&history, 1_048_580, "nightly-1/run", None).as_deref(), Some("schedule"));
    assert_eq!(started_by(&history, 1_048_581, "nightly-2/run", None).as_deref(), Some("file_changed"));
    assert_eq!(started_by(&history, 1_048_582, "nightly-3/run", None), None, "a pane that no run began was started by a person");
}

#[test]
fn a_pane_with_the_number_of_an_old_seat_but_another_name_is_not_that_run() {
    let history = [run(1, "agent_done", vec![seat(1_048_580, "nightly-1/run", None)])];
    assert_eq!(started_by(&history, 1_048_580, "helper", None), None, "the server numbers its panes from the same place at each start");
    assert_eq!(started_by(&history, 1_048_580, "Nightly-1/Run", None).as_deref(), Some("agent_done"), "the case of a name is not told apart");
}

#[test]
fn a_seat_on_another_computer_is_not_a_pane_of_this_one() {
    let history = [run(1, "schedule", vec![seat(7, "nightly-1/run", Some("devbox"))])];
    assert_eq!(started_by(&history, 7, "nightly-1/run", None), None);
    assert_eq!(started_by(&history, 7, "nightly-1/run", Some("devbox")).as_deref(), Some("schedule"));
}

#[test]
fn of_two_runs_with_the_same_pane_and_name_the_newest_is_the_one() {
    let history = [run(1, "schedule", vec![seat(9, "x-1/run", None)]), run(2, "manual", vec![seat(9, "x-1/run", None)])];
    assert_eq!(started_by(&history, 9, "x-1/run", None).as_deref(), Some("manual"));
}

#[test]
fn the_run_that_began_a_pane_names_the_schedule_that_made_it() {
    let mut first = run(1, "schedule", vec![seat(9, "x-1/run", None)]);
    first.schedule = "weekly".to_string();
    let history = [first, run(2, "schedule", vec![seat(10, "x-2/run", None)])];
    assert_eq!(began_by(&history, 9, "x-1/run", None).map(|run| run.schedule.as_str()), Some("weekly"));
    assert_eq!(began_by(&history, 10, "x-2/run", None).map(|run| run.schedule.as_str()), Some("nightly"));
    assert!(began_by(&history, 11, "x-3/run", None).is_none());
}
