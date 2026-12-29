//! What the agent of a run used is told from the files of the sessions of its seats, whole or not at all, and the session of a seat is the one that its own pane last said it was in: not one that a person's
//! Terminal says, and not one that a pane of another run says that has the number now. No file is read and no socket is opened here; the host hands in what the files said.

use super::used::{MOST_NOTES, of_seats};
use super::*;
use crate::runs::Spent;
use crate::sessions::{Digest, Usage};
use crate::wire::{PaneInfo, pane_info_for_test};

const SERVER: u64 = 7;

/// What a file of a session said: `fresh` and `out` tokens, and `cost_nanos` where the agent recorded a cost (a digest says none as a zero).
fn digest(fresh: u64, out: u64, cost_nanos: u64) -> Option<Digest> {
    Some(Digest { usage: Some(Usage { fresh, out, ..Usage::default() }), cost_nanos, ..Digest::default() })
}

fn spent(tokens: Option<u64>, cost_nanos: Option<u64>) -> Option<Spent> {
    Some(Spent { tokens, cost_nanos })
}

#[test]
fn a_session_that_used_tokens_and_recorded_a_cost_tells_both_and_one_that_recorded_no_cost_tells_its_tokens_only() {
    assert_eq!(of_seats(&[digest(120, 30, 310_000_000)]), spent(Some(150), Some(310_000_000)));
    assert_eq!(of_seats(&[digest(120, 30, 0)]), spent(Some(150), None), "no cost was recorded, and that is no zero");
}

#[test]
fn a_file_that_was_not_read_is_no_number_and_a_file_that_says_zero_is_one() {
    assert_eq!(of_seats(&[]), None, "a run with no seat");
    assert_eq!(of_seats(&[None]), None, "the file was not found");
    assert_eq!(of_seats(&[Some(Digest::default())]), None, "the file says nothing of what was used");
    assert_eq!(of_seats(&[digest(0, 0, 0)]), spent(Some(0), None), "the file says that nothing was used");
}

#[test]
fn a_run_of_two_seats_is_told_in_each_part_only_where_both_seats_tell_it() {
    assert_eq!(of_seats(&[digest(100, 50, 10), digest(1, 2, 5)]), spent(Some(153), Some(15)));
    assert_eq!(of_seats(&[digest(100, 0, 5), digest(1, 2, 0)]), spent(Some(103), None), "one seat recorded no cost, so the cost of the run is not whole");
    assert_eq!(of_seats(&[digest(100, 0, 5), None]), None, "a seat whose file was not found leaves the run's use unknown");
}

fn seat(pane: u32, name: &str) -> Seat {
    Seat { pane, name: name.to_string(), machine: None, watch: true }
}

/// The pane `id`, named as a run names it, whose agent said it is in `session`, in `cwd`.
fn pane(id: u32, name: &str, session: Option<&str>, cwd: Option<&str>) -> PaneInfo {
    let status = serde_json::json!({ "state": "working", "serial": 1, "session": session });
    PaneInfo { name: Some(name.to_string()), cwd: cwd.map(str::to_string), status: Some(serde_json::from_value(status).unwrap()), ..pane_info_for_test(id) }
}

#[test]
fn the_session_that_the_pane_of_a_kept_seat_says_is_noted_and_found_by_the_name_of_the_seat_alone() {
    let mut held = Held::default();
    held.bind("", 5, "nightly-3/run", SERVER);
    let mut said = Said::default();
    said.note(SERVER, &[pane(5, "nightly-3/run", Some("sess-a"), Some("/work/app"))], &held);
    assert_eq!(said.of(&seat(5, "nightly-3/run")), Some(("sess-a", Some("/work/app"))));
    // Another run's pane that has the number now is not the seat, whatever it says.
    assert_eq!(said.of(&seat(5, "nightly-4/run")), None);
    assert_eq!(said.of(&seat(6, "nightly-3/run")), None);
}

#[test]
fn a_remote_seat_with_the_same_number_and_name_cannot_read_or_release_a_local_session() {
    let mut held = Held::default();
    held.bind("", 5, "nightly-3/run", SERVER);
    let mut said = Said::default();
    said.note(SERVER, &[pane(5, "nightly-3/run", Some("sess-a"), None)], &held);
    let remote = Seat { machine: Some("box".into()), ..seat(5, "nightly-3/run") };
    assert_eq!(said.of(&remote), None);
    said.release(&remote);
    let local = Seat { machine: Some(String::new()), ..seat(5, "nightly-3/run") };
    assert_eq!(said.of(&local), Some(("sess-a", None)));
    said.release(&local);
    assert_eq!(said.len(), 0);
}

#[test]
fn a_pane_that_is_not_shown_to_be_a_seat_of_that_server_is_not_noted() {
    let mut held = Held::default();
    held.bind("", 5, "nightly-3/run", SERVER);
    let mut said = Said::default();
    // A Terminal of the person's, with an agent in it: no run started it.
    said.note(SERVER, &[pane(6, "terminal", Some("sess-b"), None)], &held);
    // The pane of that number on a server that was started again is not the seat that the first one gave it to.
    said.note(SERVER + 1, &[pane(5, "nightly-3/run", Some("sess-c"), None)], &held);
    assert_eq!(said.len(), 0);
}

#[test]
fn a_pane_that_says_no_session_is_not_noted_and_does_not_take_back_what_it_said_before() {
    let mut held = Held::default();
    held.bind("", 5, "nightly-3/run", SERVER);
    let mut said = Said::default();
    said.note(SERVER, &[pane(5, "nightly-3/run", None, None)], &held);
    assert_eq!(said.len(), 0);
    said.note(SERVER, &[pane(5, "nightly-3/run", Some("sess-a"), None)], &held);
    said.note(SERVER, &[pane(5, "nightly-3/run", None, None)], &held);
    assert_eq!(said.of(&seat(5, "nightly-3/run")), Some(("sess-a", None)), "the pane is back at its shell, and what it said of its session stands");
}

#[test]
fn a_note_goes_when_its_run_is_told_of_and_the_table_does_not_grow_without_bound() {
    let mut held = Held::default();
    let mut said = Said::default();
    let panes: Vec<PaneInfo> = (0..MOST_NOTES as u32 + 5)
        .map(|id| {
            held.bind("", id, &format!("job-{id}/run"), SERVER);
            pane(id, &format!("job-{id}/run"), Some("sess"), None)
        })
        .collect();
    for pane in &panes {
        said.note(SERVER, std::slice::from_ref(pane), &held);
    }
    assert_eq!(said.len(), MOST_NOTES);
    assert_eq!(said.of(&seat(0, "job-0/run")), None, "the oldest went first");
    let last = MOST_NOTES as u32 + 4;
    assert!(said.of(&seat(last, &format!("job-{last}/run"))).is_some());
    said.release(&seat(last, &format!("job-{last}/run")));
    assert_eq!(said.len(), MOST_NOTES - 1);
    said.release(&seat(last - 1, "another/run"));
    assert_eq!(said.len(), MOST_NOTES - 1, "a seat that is not the noted one lets go of nothing");
}
