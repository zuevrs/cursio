//! A start whose answer was lost, a program that stopped in the middle, a Manager that came back: every one finds its assignment by the id (which is the key of the start), nothing is
//! begun twice, a worker that began is never moved, and what cannot be told is held for the person and never sent again by Cursio.

use super::super::drive::{cancel, request, tick};
use super::super::facts::Standing;
use super::super::ledger::{State, Store, id_from};
use super::super::{ACK_WAIT, LEASE};
use crate::testkit::dispatch_sim::{Sim, Start, ask, hold_a_place, need, order, store};

/// A world where this Computer is full, so that the work goes to devbox.
fn devbox_only() -> Sim {
    let sim = Sim::new();
    sim.add("devbox", 2);
    sim.with(None, |host| {
        host.working = Some(1);
        host.limit = Some(1);
    });
    sim
}

fn state(store: &Store, id: &str) -> State {
    store.read().unwrap().get(id).unwrap().state.clone()
}

/// Time passes in steps, each with a pass of the driver, as a window's timer or `cursio agent dispatch run` would make them.
fn pass_through(sim: &Sim, store: &Store, steps: &[u64]) {
    for seconds in steps {
        sim.tick(*seconds);
        tick(store, sim).unwrap();
    }
}

#[test]
fn a_start_whose_answer_was_lost_is_held_for_the_person_and_is_never_sent_again() {
    let sim = devbox_only();
    sim.with(Some("devbox"), |host| host.start = Start::LosesAnswer);
    let store = store(&sim, "lost-answer");
    let placed = request(&store, &sim, ask("a")).unwrap().0;
    assert!(matches!(&placed.state, State::Unknown { computer, why, .. } if computer.as_deref() == Some("devbox") && why == "the connection broke"), "{placed:?}");
    assert_eq!(sim.began(), 1, "the start began there; only its answer was lost");
    // However long it is left, and whatever the Computer remembers or has become, nothing is sent a second time: a Computer forgets a key when its worker has ended, so asking again could begin another.
    pass_through(&sim, &store, &[ACK_WAIT + 1, 600, 3_600, 7_200]);
    assert_eq!(sim.of(Some("devbox"), |host| host.sent.clone()), vec![placed.id.clone()], "one start was sent, with the key that is the id");
    assert_eq!(sim.began(), 1);
    assert!(matches!(state(&store, &placed.id), State::Unknown { .. }));
    // It may be running there, so it still counts for a place on devbox.
    assert_eq!(store.read().unwrap().ours_on(Some("devbox"), None), 1);
}

#[test]
fn a_start_that_never_arrived_is_held_in_the_same_way_because_nobody_can_tell_the_two_apart() {
    let sim = devbox_only();
    sim.with(Some("devbox"), |host| host.start = Start::NeverArrives);
    let store = store(&sim, "never-arrived");
    let placed = request(&store, &sim, ask("a")).unwrap().0;
    assert_eq!(sim.began(), 0);
    assert!(matches!(placed.state, State::Unknown { .. }), "{placed:?}");
    // The Computer is well again, and a pass does not send it the work it may not have had.
    sim.with(Some("devbox"), |host| host.start = Start::Works);
    pass_through(&sim, &store, &[ACK_WAIT + 1, 600]);
    assert_eq!(sim.of(Some("devbox"), |host| host.sent.len()), 1);
    assert_eq!(sim.began(), 0);
}

#[test]
fn what_the_person_lets_go_of_frees_its_place_and_is_not_sent() {
    let sim = devbox_only();
    sim.with(Some("devbox"), |host| host.start = Start::LosesAnswer);
    let store = store(&sim, "let-go");
    let placed = request(&store, &sim, ask("a")).unwrap().0;
    assert_eq!(store.read().unwrap().ours_on(Some("devbox"), None), 1);
    let after = cancel(&store, &placed.id).unwrap();
    assert!(matches!(after, State::Cancelled { .. }), "{after:?}");
    assert_eq!(store.read().unwrap().ours_on(Some("devbox"), None), 0);
    assert_eq!(sim.of(Some("devbox"), |host| host.sent.len()), 1, "letting go sends nothing");
}

#[test]
fn a_program_that_stopped_after_writing_the_start_down_leaves_it_held_once_the_wait_is_over() {
    let sim = devbox_only();
    let store = store(&sim, "stopped-sent");
    let id = hold_a_place(&sim, &store, "a");
    // The program wrote `Sent` and died before it made the start or heard of it.
    let sending = store.change(|ledger, now| Ok(ledger.mark_sent(&id, now))).unwrap();
    assert!(sending.is_some());
    pass_through(&sim, &store, &[ACK_WAIT - 1]);
    assert!(matches!(state(&store, &id), State::Sent { .. }), "another program may still be waiting for the answer: it is left alone");
    pass_through(&sim, &store, &[2]);
    assert!(matches!(state(&store, &id), State::Unknown { .. }), "{:?}", state(&store, &id));
    pass_through(&sim, &store, &[600, 600]);
    assert_eq!(sim.of(Some("devbox"), |host| host.sent.len()), 0, "nothing was ever sent by anyone else");
    assert_eq!(sim.began(), 0);
}

#[test]
fn programs_that_pass_together_over_one_placed_start_send_it_once() {
    let sim = devbox_only();
    let store = store(&sim, "together");
    let placed = request(&store, &sim, ask("a")).unwrap().0;
    assert!(matches!(placed.state, State::Started { .. }));
    std::thread::scope(|scope| {
        for _ in 0..4 {
            scope.spawn(|| {
                let _ = tick(&store, &sim);
            });
        }
    });
    assert_eq!(sim.of(Some("devbox"), |host| host.sent.len()), 1);
    assert_eq!(sim.began(), 1);
}

#[test]
fn a_refusal_of_the_first_start_is_a_clean_no_and_frees_the_place() {
    let sim = devbox_only();
    sim.with(Some("devbox"), |host| host.start = Start::Refuses("refused: pane 7 may not start agents".to_string()));
    let store = store(&sim, "refused-first");
    let placed = request(&store, &sim, ask("a")).unwrap().0;
    assert_eq!(placed.state, State::Refused { why: "refused: pane 7 may not start agents".to_string() });
    assert_eq!(store.read().unwrap().ours_on(Some("devbox"), None), 0);
}

#[test]
fn a_manager_that_comes_back_finds_what_it_asked_for_by_its_key() {
    let sim = devbox_only();
    sim.with(Some("devbox"), |host| host.start = Start::LosesAnswer);
    let first = store(&sim, "comes-back");
    let placed = request(&first, &sim, ask("review")).unwrap().0;
    // A new program reads the same file: it is another Store, as another process is.
    let second = Store::at(first.file().to_path_buf()).with_clock(sim.clock());
    let (again, new) = request(&second, &sim, ask("review")).unwrap();
    assert!(!new);
    assert_eq!(again.id, placed.id);
    assert_eq!(sim.began(), 1);
    assert_eq!(sim.of(Some("devbox"), |host| host.sent.len()), 1, "asking again with the key only reports how the assignment stands");
}

#[test]
fn a_program_that_stopped_after_holding_a_place_and_before_sending_leaves_nothing_sent() {
    let sim = devbox_only();
    let store = store(&sim, "stopped-held");
    let id = hold_a_place(&sim, &store, "a");
    // The program is gone. Its lease runs out, and the place is free for the next pass, which sends exactly once.
    sim.tick(LEASE + 1);
    tick(&store, &sim).unwrap();
    assert!(matches!(state(&store, &id), State::Started { .. }), "{:?}", state(&store, &id));
    assert_eq!(sim.began(), 1);
}

#[test]
fn a_place_that_is_held_is_not_taken_by_another_pass_until_its_lease_runs_out() {
    let sim = devbox_only();
    let store = store(&sim, "lease");
    let id = hold_a_place(&sim, &store, "a");
    tick(&store, &sim).unwrap();
    assert!(matches!(state(&store, &id), State::Reserved { .. }), "another pass leaves a held place alone");
    assert_eq!(sim.began(), 0);
}

#[test]
fn a_worker_that_began_is_never_moved_whatever_happens_to_its_computer() {
    let sim = devbox_only();
    let store = store(&sim, "never-moved");
    let placed = request(&store, &sim, ask("a")).unwrap().0;
    assert!(matches!(placed.state, State::Started { .. }));
    sim.with(Some("devbox"), |host| host.up = false);
    sim.take_back("devbox");
    sim.with(None, |host| {
        host.working = Some(0);
        host.limit = Some(0);
    });
    for _ in 0..3 {
        sim.tick(600);
        tick(&store, &sim).unwrap();
    }
    assert!(matches!(&state(&store, &placed.id), State::Started { computer, .. } if computer.as_deref() == Some("devbox")));
    assert_eq!(sim.began(), 1);
    assert_eq!(sim.of(None, |host| host.began.len()), 0);
}

#[test]
fn workers_that_are_over_free_their_places_and_a_computer_that_does_not_say_frees_none() {
    let sim = Sim::new();
    sim.add("devbox", 1);
    sim.with(None, |host| {
        host.working = Some(1);
        host.limit = Some(1);
    });
    let store = store(&sim, "reaping");
    let first = request(&store, &sim, ask("a")).unwrap().0;
    let second = request(&store, &sim, ask("b")).unwrap().0;
    assert_eq!(second.state, State::Waiting);
    // The Computer does not say how its panes stand: the worker is still counted.
    sim.with(Some("devbox"), |host| host.panes = None);
    sim.tick(60);
    tick(&store, &sim).unwrap();
    assert!(matches!(state(&store, &first.id), State::Started { .. }));
    assert_eq!(state(&store, &second.id), State::Waiting);
    // It says the pane is done, and the place is free: the next worker takes it.
    let pane = sim.of(Some("devbox"), |host| host.began[0].1);
    sim.with(Some("devbox"), |host| {
        host.panes = Some(Vec::new());
        host.pane_is(pane, Some(Standing::Over));
    });
    sim.tick(60);
    tick(&store, &sim).unwrap();
    assert!(matches!(state(&store, &first.id), State::Over { .. }));
    assert!(matches!(state(&store, &second.id), State::Started { .. }), "{:?}", state(&store, &second.id));
    let _ = (need(), order("x"), id_from(7, "a"));
}
