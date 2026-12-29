//! Work that waits for a Manager that was closed is let go of and is never started, whatever frees up; work that was sent or began, and work that no Manager asked for, stays as it is; and a Computer
//! that cannot say which panes are there lets go of nothing. Closing a Manager ends the workers it started, and work that is not started yet is one of them.

use super::super::drive::{request, tick};
use super::super::ledger::{Request, State};
use crate::testkit::dispatch_sim::{Sim, ask, store};

/// A world where this Computer and devbox are both full, so that every start waits.
fn full() -> Sim {
    let sim = Sim::new();
    sim.add("devbox", 1);
    for name in [None, Some("devbox")] {
        sim.with(name, |host| {
            host.working = Some(1);
            host.limit = Some(1);
        });
    }
    sim
}

fn from(manager: u32, key: &str) -> Request {
    Request { manager, ..ask(key) }
}

#[test]
fn work_that_waits_for_a_manager_that_was_closed_is_let_go_of_and_is_not_started_when_a_place_frees() {
    let sim = full();
    let store = store(&sim, "closed-manager");
    let gone = request(&store, &sim, from(4, "gone")).unwrap().0;
    let there = request(&store, &sim, from(5, "there")).unwrap().0;
    assert_eq!((&gone.state, &there.state), (&State::Waiting, &State::Waiting));
    // The pane of the first Manager is closed, and devbox is free at the same moment.
    sim.closed.lock().unwrap().push(4);
    sim.with(Some("devbox"), |host| host.working = Some(0));
    sim.tick(60);
    tick(&store, &sim).unwrap();
    let ledger = store.read().unwrap();
    assert!(matches!(&ledger.get(&gone.id).unwrap().state, State::Refused { why } if why.contains("Manager") && why.contains("closed")), "{:?}", ledger.get(&gone.id));
    // The Manager that is still there got the place, and nothing was sent for the one that is not.
    assert!(matches!(&ledger.get(&there.id).unwrap().state, State::Started { computer, .. } if computer.as_deref() == Some("devbox")));
    assert_eq!(sim.of(Some("devbox"), |host| host.sent.clone()), vec![there.id.clone()]);
    // Time goes on: it stays let go of, and is not started later.
    sim.tick(600);
    tick(&store, &sim).unwrap();
    assert_eq!(sim.began(), 1);
}

#[test]
fn a_start_that_began_and_work_that_no_manager_asked_for_stay_as_they_are_when_a_manager_is_closed() {
    let sim = Sim::new();
    sim.add("devbox", 1);
    let store = store(&sim, "closed-left");
    let began = request(&store, &sim, from(4, "began")).unwrap().0;
    assert!(matches!(began.state, State::Started { .. }), "{began:?}");
    // Both Computers fill: what is asked now waits, for the Manager and for a person's own command (no Manager, pane 0).
    for name in [None, Some("devbox")] {
        sim.with(name, |host| {
            host.working = Some(1);
            host.limit = Some(1);
        });
    }
    let waits = request(&store, &sim, from(4, "waits")).unwrap().0;
    let persons = request(&store, &sim, from(0, "persons")).unwrap().0;
    assert_eq!((&waits.state, &persons.state), (&State::Waiting, &State::Waiting));
    // The Manager is closed, and the Computer even says so of pane 0.
    sim.closed.lock().unwrap().extend([0, 4]);
    sim.tick(60);
    tick(&store, &sim).unwrap();
    let ledger = store.read().unwrap();
    assert!(matches!(ledger.get(&waits.id).unwrap().state, State::Refused { .. }), "what waited for the Manager is let go of");
    assert!(matches!(ledger.get(&began.id).unwrap().state, State::Started { .. }), "the worker that began is not touched by this: closing its pane is what ends it");
    assert_eq!(ledger.get(&persons.id).unwrap().state, State::Waiting, "a command of the person's own has no Manager to be closed");
}

#[test]
fn a_computer_that_does_not_say_a_manager_is_gone_lets_go_of_nothing() {
    let sim = full();
    let store = store(&sim, "closed-unsaid");
    let waits = request(&store, &sim, from(4, "waits")).unwrap().0;
    for _ in 0..3 {
        sim.tick(120);
        tick(&store, &sim).unwrap();
    }
    assert_eq!(store.read().unwrap().get(&waits.id).unwrap().state, State::Waiting);
}
