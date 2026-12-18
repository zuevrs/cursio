//! What a person or an agent reads of an assignment on a command line: the answer of `agent start --anywhere` and of `agent dispatch`, in each state it can be in.

use super::super::drive::request;
use super::super::ledger::State;
use super::super::words;
use crate::testkit::dispatch_sim::{Sim, Start, ask, store};

/// This Computer full, and devbox the only place there is.
fn devbox_only() -> Sim {
    let sim = Sim::new();
    sim.add("devbox", 1);
    sim.with(None, |host| {
        host.working = Some(1);
        host.limit = Some(1);
    });
    sim
}

fn document(text: &str) -> serde_json::Value {
    serde_json::from_str(text).unwrap_or_else(|error| panic!("{error}: {text}"))
}

#[test]
fn a_worker_that_began_is_told_as_a_plain_start_tells_it() {
    // devbox is on the person's list so that there is something to choose from; this Computer fits and is the first.
    let sim = Sim::new();
    sim.add("devbox", 1);
    let placed = request(&store(&sim, "say-began"), &sim, ask("a")).unwrap().0;
    let State::Started { pane, .. } = placed.state else { panic!("{placed:?}") };
    assert_eq!(words::report(&placed, false), Ok(pane.to_string()));
    let said = document(&words::report(&placed, true).unwrap());
    assert_eq!((said["state"].as_str(), said["pane"].as_u64(), said["id"].as_str()), (Some("started"), Some(u64::from(pane)), Some(placed.id.as_str())));
    assert!(said["computer"].is_null());
    assert_eq!(words::elsewhere_note(&placed), None, "a pane of this Computer needs no note");
}

#[test]
fn a_worker_that_began_elsewhere_says_that_its_number_is_not_a_pane_here() {
    let sim = devbox_only();
    let placed = request(&store(&sim, "say-there"), &sim, ask("a")).unwrap().0;
    let note = words::elsewhere_note(&placed).expect("a note for a pane of another Computer");
    assert!(note.contains("devbox") && note.contains("--machine devbox"), "{note}");
    let said = document(&words::report(&placed, true).unwrap());
    assert_eq!(said["computer"].as_str(), Some("devbox"));
}

#[test]
fn work_that_waits_says_why_for_each_computer_and_how_to_take_it_back() {
    let sim = devbox_only();
    sim.with(Some("devbox"), |host| {
        host.up = false;
        host.why_down = "ssh: connect timed out".to_string();
    });
    let placed = request(&store(&sim, "say-waits"), &sim, ask("a")).unwrap().0;
    assert_eq!(placed.state, State::Waiting);
    let text = words::report(&placed, false).unwrap();
    assert!(text.starts_with("waiting:"), "{text}");
    assert!(text.contains(&placed.id) && text.contains("this computer") && text.contains("devbox") && text.contains("ssh: connect timed out"), "{text}");
    assert!(text.contains(&format!("cursio agent dispatch cancel {}", placed.id)), "{text}");
    let said = document(&words::report(&placed, true).unwrap());
    assert_eq!(said["state"].as_str(), Some("waiting"));
    let reasons = said["reasons"].as_array().unwrap();
    assert_eq!(reasons.len(), 2, "one reason for each Computer that was looked at: {said}");
    assert!(reasons[0]["computer"].is_null() && reasons[1]["computer"].as_str() == Some("devbox"));
    let line = words::line(&placed);
    assert!(line.starts_with(&placed.id) && line.contains("waiting for a computer that fits") && line.contains("devbox"), "{line}");
}

#[test]
fn a_start_that_cannot_go_is_a_refusal_that_begins_as_every_refusal_does() {
    let sim = devbox_only();
    sim.with(Some("devbox"), |host| host.start = Start::Refuses("refused: six workers are at work".to_string()));
    let placed = request(&store(&sim, "say-refused"), &sim, ask("a")).unwrap().0;
    assert_eq!(words::report(&placed, false), Err("refused: six workers are at work".to_string()), "a Computer's own refusal is not given a second `refused:`");
    assert_eq!(words::report(&placed, true), Err("refused: six workers are at work".to_string()));
    let waited_too_long = State::Refused { why: "no Computer fit for twelve hours".to_string() };
    assert_eq!(words::state(&waited_too_long), "refused: no Computer fit for twelve hours");
}

#[test]
fn a_start_that_may_have_been_made_says_where_and_how_to_let_it_go() {
    let sim = devbox_only();
    sim.with(Some("devbox"), |host| host.start = Start::LosesAnswer);
    let placed = request(&store(&sim, "say-unknown"), &sim, ask("a")).unwrap().0;
    let Err(text) = words::report(&placed, false) else { panic!("{placed:?}") };
    assert!(text.contains(&placed.id) && text.contains("devbox") && text.contains("never made again"), "{text}");
    assert!(text.contains(&format!("cursio agent dispatch cancel {}", placed.id)), "{text}");
    assert!(words::state(&placed.state).contains("may be running on devbox"), "{}", words::state(&placed.state));
}

#[test]
fn what_is_taken_back_is_no_start() {
    let sim = devbox_only();
    sim.with(Some("devbox"), |host| host.up = false);
    let store = store(&sim, "say-cancelled");
    let placed = request(&store, &sim, ask("a")).unwrap().0;
    super::super::drive::cancel(&store, &placed.id).unwrap();
    let after = store.read().unwrap().get(&placed.id).unwrap().clone();
    assert_eq!(words::report(&after, false), Err("refused: it was taken back before it was sent".to_string()));
    assert_eq!(words::state(&after.state), "taken back");
}
