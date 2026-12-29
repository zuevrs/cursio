//! A machine that was full and is free takes the work that waited for it, once: not twice by two programs that notice at the same moment, not out of the order it waited in, and not before
//! it was looked at again (a wait that grows). The same steps are what the window's timer and `cursio agent dispatch run` take.

use super::super::drive::{pause_for, request, tick};
use super::super::facts::Standing;
use super::super::ledger::State;
use super::super::WAIT_MOST;
use crate::testkit::dispatch_sim::{Sim, ask, store};

/// This Computer full, and devbox with room for ONE worker, which `first` takes.
fn one_place() -> (Sim, super::super::ledger::Store, String) {
    let sim = Sim::new();
    sim.add("devbox", 1);
    sim.with(None, |host| {
        host.working = Some(1);
        host.limit = Some(1);
    });
    let store = store(&sim, &format!("freed-{}", std::thread::current().name().unwrap_or("t").replace("::", "-")));
    let first = request(&store, &sim, ask("first")).unwrap().0;
    assert!(matches!(first.state, State::Started { .. }), "{first:?}");
    (sim, store, first.id)
}

fn finish(sim: &Sim, id_of_pane: u32) {
    sim.with(Some("devbox"), |host| host.pane_is(id_of_pane, Some(Standing::Over)));
}

fn state(store: &super::super::ledger::Store, id: &str) -> State {
    store.read().unwrap().get(id).unwrap().state.clone()
}

#[test]
fn a_machine_that_is_freed_takes_the_waiting_work_exactly_once() {
    let (sim, store, _first) = one_place();
    let waiting = request(&store, &sim, ask("second")).unwrap().0;
    assert_eq!(waiting.state, State::Waiting);
    let pane = sim.of(Some("devbox"), |host| host.began[0].1);
    // Nothing changed: ticking again begins nothing.
    sim.tick(30);
    tick(&store, &sim).unwrap();
    assert_eq!(sim.began(), 1);
    // The first worker ends, and the place is free.
    finish(&sim, pane);
    sim.tick(30);
    let changed = tick(&store, &sim).unwrap();
    assert_eq!(changed.len(), 1);
    assert!(matches!(state(&store, &waiting.id), State::Started { .. }));
    assert_eq!(sim.began(), 2);
    for _ in 0..4 {
        sim.tick(120);
        tick(&store, &sim).unwrap();
    }
    assert_eq!(sim.began(), 2, "it began once, and no pass began it again");
    assert_eq!(sim.of(Some("devbox"), |host| host.sent.iter().filter(|key| **key == waiting.id).count()), 1);
}

#[test]
fn two_programs_that_notice_at_the_same_moment_begin_the_work_once() {
    let (sim, store, _first) = one_place();
    let waiting = request(&store, &sim, ask("second")).unwrap().0;
    let pane = sim.of(Some("devbox"), |host| host.began[0].1);
    finish(&sim, pane);
    sim.tick(30);
    std::thread::scope(|scope| {
        for _ in 0..4 {
            scope.spawn(|| {
                let _ = tick(&store, &sim);
            });
        }
    });
    assert_eq!(sim.began(), 2);
    assert!(matches!(state(&store, &waiting.id), State::Started { .. }), "{:?}", state(&store, &waiting.id));
    assert_eq!(sim.of(Some("devbox"), |host| host.sent.iter().filter(|key| **key == waiting.id).count()), 1);
}

#[test]
fn what_a_computer_said_before_a_worker_began_never_says_that_worker_is_gone() {
    use super::super::facts::Facts;
    let sim = Sim::new();
    sim.add("devbox", 2);
    sim.with(None, |host| {
        host.working = Some(1);
        host.limit = Some(1);
    });
    let store = store(&sim, "freed-before-began");
    let first = request(&store, &sim, ask("first")).unwrap().0;
    let second = request(&store, &sim, ask("second")).unwrap().0;
    let (State::Started { pane: one, .. }, State::Started { pane: two, .. }) = (first.state.clone(), second.state.clone()) else { panic!("{first:?} {second:?}") };
    // A look made after the first began and before the second did: it asked after the first pane only, and the first had ended.
    let said = Facts { panes: Some(vec![(one, Standing::Over)]), ..Facts::default() };
    let gone = store.change(|ledger, now| Ok(ledger.reap(Some("devbox"), &[one], &said, now))).unwrap();
    assert_eq!(gone, vec![first.id.clone()], "the pane that was asked after is judged");
    assert!(matches!(state(&store, &second.id), State::Started { pane, .. } if pane == two), "{:?}", state(&store, &second.id));
    // Asked after, and not in the list: that one is gone.
    let none = Facts { panes: Some(Vec::new()), ..Facts::default() };
    let gone = store.change(|ledger, now| Ok(ledger.reap(Some("devbox"), &[two], &none, now))).unwrap();
    assert_eq!(gone, vec![second.id.clone()]);
}

#[test]
fn waiting_work_goes_in_the_order_it_waited() {
    let (sim, store, _first) = one_place();
    let mut ids = Vec::new();
    for name in ["a", "b", "c"] {
        sim.tick(1);
        ids.push(request(&store, &sim, ask(name)).unwrap().0.id);
    }
    for (round, expected) in ids.iter().enumerate() {
        let panes: Vec<u32> = sim.of(Some("devbox"), |host| host.began.iter().map(|(_, pane, ..)| *pane).collect());
        finish(&sim, *panes.last().unwrap());
        sim.tick(60);
        tick(&store, &sim).unwrap();
        assert!(matches!(state(&store, expected), State::Started { .. }), "round {round}: {:?}", state(&store, expected));
        for later in &ids[round + 1..] {
            assert_eq!(state(&store, later), State::Waiting);
        }
    }
}

#[test]
fn a_computer_that_comes_back_takes_the_work_that_waited_for_it_after_the_pause() {
    let sim = Sim::new();
    sim.add("devbox", 1);
    sim.with(None, |host| {
        host.working = Some(1);
        host.limit = Some(1);
    });
    sim.with(Some("devbox"), |host| host.up = false);
    let store = store(&sim, "comes-back");
    let waiting = request(&store, &sim, ask("a")).unwrap().0;
    assert_eq!(waiting.state, State::Waiting);
    sim.with(Some("devbox"), |host| host.up = true);
    sim.tick(pause_for(0) - 1);
    tick(&store, &sim).unwrap();
    assert_eq!(state(&store, &waiting.id), State::Waiting, "it was looked at a moment ago and is left alone until the pause is over");
    sim.tick(2);
    tick(&store, &sim).unwrap();
    assert!(matches!(state(&store, &waiting.id), State::Started { .. }));
    assert_eq!(sim.began(), 1);
}

#[test]
fn the_pause_between_looks_grows_with_the_wait_and_stops_growing() {
    assert_eq!(pause_for(0), 15);
    assert_eq!(pause_for(600), 75);
    assert_eq!(pause_for(10_000_000), 300);
}

#[test]
fn work_that_waited_too_long_is_let_go_of() {
    let sim = Sim::new();
    sim.add("devbox", 1);
    sim.with(None, |host| {
        host.working = Some(1);
        host.limit = Some(1);
    });
    sim.with(Some("devbox"), |host| host.up = false);
    let store = store(&sim, "expired");
    let waiting = request(&store, &sim, ask("a")).unwrap().0;
    sim.tick(WAIT_MOST + 1);
    sim.with(Some("devbox"), |host| host.up = true);
    tick(&store, &sim).unwrap();
    assert!(matches!(state(&store, &waiting.id), State::Refused { .. }));
    assert_eq!(sim.began(), 0, "work that was let go of is not started by a Computer that comes back");
}
