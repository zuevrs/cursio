//! What a window shows of the assignments that are not panes yet (`shown`): a row for each that waits, is being started, or is held for the person, none for the rest; the Computer that a
//! waiting row names is the one that waiting can mend; and the ledger's file is read when it changed and not otherwise.

use super::super::drive::{cancel, request};
use super::super::facts::AgentFacts;
use super::super::shown::{self, Stand};
use crate::testkit::dispatch_sim::{Sim, Start, ask, hold_a_place, store};

/// This Computer and devbox both full: nothing fits, and both may have room later.
fn both_full() -> Sim {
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

/// This Computer fits and is the first; devbox is on the person's list so that there is something to choose from.
fn here_and_devbox() -> Sim {
    let sim = Sim::new();
    sim.add("devbox", 1);
    sim
}

#[test]
fn work_that_waits_is_a_row_that_names_the_computer_it_waits_for_and_why() {
    let sim = both_full();
    let placed = request(&store(&sim, "shown-waits"), &sim, ask("a")).unwrap().0;
    let row = shown::row_of(&placed).expect("work that waits has a row");
    assert_eq!((row.stand, row.manager, row.id.as_str(), row.name.as_str()), (Stand::Waiting, 7, placed.id.as_str(), "a"));
    // Both are full and either can have room again: it waits for the first, which is this one.
    assert_eq!(row.computer, Some(None));
    assert!(row.why.as_deref().is_some_and(|why| why.starts_with("this computer")), "{:?}", row.why);
}

#[test]
fn the_computer_that_a_row_waits_for_is_the_first_that_waiting_can_mend_and_not_one_that_it_cannot() {
    let sim = both_full();
    // This Computer does not have the agent: waiting does not mend that. devbox is full: waiting does.
    sim.with(None, |host| host.agent = Some(AgentFacts { found: false, account: None, spent: false, models: None }));
    let placed = request(&store(&sim, "shown-mends"), &sim, ask("a")).unwrap().0;
    let row = shown::row_of(&placed).expect("it waits");
    assert_eq!(row.computer, Some(Some("devbox".to_string())));
    assert!(row.why.as_deref().is_some_and(|why| why.starts_with("devbox:")), "{:?}", row.why);
}

#[test]
fn a_start_that_is_being_made_and_one_that_is_held_for_the_person_are_rows_and_say_where() {
    let sim = here_and_devbox();
    let held = store(&sim, "shown-being-made");
    let id = hold_a_place(&sim, &held, "a");
    let rows = shown::rows_of(&held.read().unwrap().items);
    assert_eq!(rows.len(), 1);
    assert_eq!((rows[0].id.as_str(), rows[0].stand, rows[0].computer.clone()), (id.as_str(), Stand::Starting, Some(None)));

    let lost = here_and_devbox();
    lost.with(None, |host| host.start = Start::LosesAnswer);
    let unknown = store(&lost, "shown-held");
    request(&unknown, &lost, ask("b")).unwrap();
    let rows = shown::rows_of(&unknown.read().unwrap().items);
    assert_eq!(rows.len(), 1);
    assert_eq!((rows[0].stand, rows[0].computer.clone()), (Stand::Held, Some(None)));
    assert!(rows[0].why.as_deref().is_some_and(|why| !why.is_empty()), "it says what was lost");
}

#[test]
fn a_worker_that_began_one_that_was_refused_and_one_that_was_taken_back_have_no_row() {
    let sim = here_and_devbox();
    let began = store(&sim, "shown-began");
    request(&began, &sim, ask("a")).unwrap();
    assert!(shown::rows_of(&began.read().unwrap().items).is_empty(), "a pane is the roster's own row now");

    let refusing = here_and_devbox();
    refusing.with(None, |host| host.start = Start::Refuses("refused: too many".to_string()));
    let refused = store(&refusing, "shown-refused");
    request(&refused, &refusing, ask("b")).unwrap();
    assert!(shown::rows_of(&refused.read().unwrap().items).is_empty(), "the refusal is said to the Manager that asked");

    let full = both_full();
    let kept = store(&full, "shown-cancelled");
    let waiting = request(&kept, &full, ask("c")).unwrap().0;
    assert_eq!(shown::rows_of(&kept.read().unwrap().items).len(), 1);
    cancel(&kept, &waiting.id).unwrap();
    assert!(shown::rows_of(&kept.read().unwrap().items).is_empty());
}

#[test]
fn a_row_that_waits_or_is_being_started_keeps_the_timer_going_and_one_that_is_held_does_not() {
    let sim = both_full();
    let waits = store(&sim, "shown-busy");
    request(&waits, &sim, ask("a")).unwrap();
    assert!(shown::busy(&shown::rows_of(&waits.read().unwrap().items)));

    let lost = here_and_devbox();
    lost.with(None, |host| host.start = Start::LosesAnswer);
    let held = store(&lost, "shown-not-busy");
    request(&held, &lost, ask("b")).unwrap();
    let rows = shown::rows_of(&held.read().unwrap().items);
    assert_eq!(rows.len(), 1);
    assert!(!shown::busy(&rows), "it waits for the person only");
    assert!(!shown::busy(&[]));
}

#[test]
fn the_ledgers_file_is_read_when_it_changed_and_not_otherwise() {
    let sim = both_full();
    let ledger = store(&sim, "shown-look");
    // No file: nothing waits, and there is nothing to remember about it.
    let first = shown::look(&ledger, None);
    assert_eq!((first.rows, first.seen), (Some(Vec::new()), None));
    // Work that waits: read, and the file's mark is handed back.
    let placed = request(&ledger, &sim, ask("a")).unwrap().0;
    let second = shown::look(&ledger, None);
    assert_eq!(second.rows.as_ref().map(Vec::len), Some(1));
    assert!(second.seen.is_some());
    // The same file at the next look: not read again, and the mark stands.
    let third = shown::look(&ledger, second.seen);
    assert_eq!((third.rows, third.seen), (None, second.seen));
    // It was taken back: the file changed, so it is read, and no row is left.
    cancel(&ledger, &placed.id).unwrap();
    let fourth = shown::look(&ledger, second.seen);
    assert_eq!(fourth.rows, Some(Vec::new()));
    assert_ne!(fourth.seen, second.seen);
}

#[test]
fn a_file_that_cannot_be_read_leaves_the_rows_as_they_were_and_is_looked_at_again() {
    let sim = both_full();
    let ledger = store(&sim, "shown-unreadable");
    request(&ledger, &sim, ask("a")).unwrap();
    std::fs::write(ledger.file(), "this is not a ledger").unwrap();
    let looked = shown::look(&ledger, None);
    assert_eq!((looked.rows, looked.seen), (None, None), "the window keeps what it showed and asks again at the next beat");
}
