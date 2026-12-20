//! A Thread that was started with its first message takes its place as its program begins (`acp::places::Places::for_a_launch`), so the Computer that is asked how many Threads work counts it while its
//! agent comes up, and the next start is judged against that count. Until the Computer shows that place the ledger counts the worker itself, and for `SHOWS_WITHIN` at most (`Ledger::unseen_on`, in
//! `handover`); once the place shows, or that time has gone by, what it knows of the worker is what the Computer says. This Computer says it by the places that are held in a folder of the test
//! (`held_in`, which is what `fit_here` reads); every other part of the world is simulated (`testkit::dispatch_sim`), and nothing here starts an agent or reaches a network.

use super::super::drive::{Ask, Computers, Sent, request, tick};
use super::super::facts::Facts;
use super::super::judge::{Allowance, Why};
use super::super::ledger::{Sending, State, Store};
use super::super::SHOWS_WITHIN;
use crate::acp::places::{self, Places};
use crate::testkit::dispatch_sim::{Sim, ask, store};
use crate::testkit::scratch::Scratch;
use std::path::PathBuf;

/// The simulated world, but for the count of the Threads at work on this Computer: that is read from the places held in `dir`, as a Computer that runs Threads reads it.
pub(super) struct Counting<'a> {
    pub(super) sim: &'a Sim,
    pub(super) dir: PathBuf,
}

impl Computers for Counting<'_> {
    fn allowed(&self) -> Vec<Allowance> {
        self.sim.allowed()
    }

    fn cap(&self) -> u32 {
        self.sim.cap()
    }

    fn elsewhere(&self, manager: u32) -> u32 {
        self.sim.elsewhere(manager)
    }

    fn look(&self, computer: Option<&str>, ask: &Ask<'_>) -> Facts {
        let mut facts = self.sim.look(computer, ask);
        if computer.is_none() {
            facts.working = places::held_in(&self.dir);
        }
        facts
    }

    fn send(&self, sending: &Sending) -> Sent {
        self.sim.send(sending)
    }
}

pub(super) fn state_of(store: &Store, id: &str) -> State {
    store.read().unwrap().get(id).unwrap().state.clone()
}

pub(super) fn is_started(state: &State) -> bool {
    matches!(state, State::Started { .. })
}

/// Seconds that go by before a pass looks again at a start that waits (`drive::pause_for` is 15 and a tenth of the time it has waited, and a pass before it leaves the start as it is).
pub(super) const AFTER_THE_PAUSE: u64 = 20;

/// This Computer with the limit that the person set on it, and one more that is allowed (a Manager that has no Computer to go to is refused) and is down: a start that this one cannot take
/// has nowhere else to go, and waits.
pub(super) fn alone(limit: u32) -> Sim {
    let sim = Sim::new();
    sim.add("devbox", 2);
    sim.with(Some("devbox"), |host| host.up = false);
    sim.with(None, |host| host.limit = Some(limit));
    sim
}

#[test]
fn the_next_start_waits_for_a_thread_that_began_before_the_look_and_has_not_begun_its_first_turn() {
    let sim = alone(1);
    let scratch = Scratch::new("launching-one");
    let dir = scratch.create().to_path_buf();
    let world = Counting { sim: &sim, dir: dir.clone() };
    let store = store(&sim, "launching-one");
    let first = request(&store, &world, ask("first")).unwrap().0;
    assert!(is_started(&first.state), "{first:?}");
    // The program of its Thread begins on this Computer and takes its place; the agent is still coming up, so no turn has begun.
    let claim = Places::new(dir.clone(), || Some(1)).for_a_launch();
    assert!(claim.is_some());
    // A later look: the Computer shows the place of the worker that was started before it, so that worker is counted once, by the Computer.
    sim.tick(30);
    let second = request(&store, &world, ask("second")).unwrap().0;
    assert_eq!(second.state, State::Waiting, "{second:?}");
    assert!(second.reasons.contains(&(None, Why::HostFull { working: 1, limit: 1 })), "{:?}", second.reasons);
    assert_eq!(sim.began(), 1, "nothing was sent for it");
    // The first Thread's turn begins in the place that it holds: the Computer still counts one Thread, and the pass that looks again waits as well.
    sim.tick(AFTER_THE_PAUSE);
    tick(&store, &world).unwrap();
    assert_eq!(state_of(&store, &second.id), State::Waiting);
    assert_eq!(sim.began(), 1);
    // The first Thread is over and its place is free: the next pass starts the second.
    drop(claim);
    sim.tick(AFTER_THE_PAUSE);
    tick(&store, &world).unwrap();
    assert!(is_started(&state_of(&store, &second.id)), "{:?}", state_of(&store, &second.id));
    assert_eq!(sim.began(), 2);
}

#[test]
fn once_the_bound_has_gone_by_what_holds_the_next_start_back_is_the_places_that_are_held_and_nothing_else() {
    // A Thread that holds no place (its launch found none free) is not at work: the Computer does not count it, and once the time in which its place may still show has gone by, the ledger does not
    // count it either. Mended to the new fact: this look was made 30 seconds after the start and the ledger took no notice of the worker; it now counts a worker whose place has not shown for
    // `SHOWS_WITHIN` (`handover`), so the look is made after that.
    let sim = alone(1);
    let scratch = Scratch::new("launching-none");
    let dir = scratch.create().to_path_buf();
    let world = Counting { sim: &sim, dir: dir.clone() };
    let store = store(&sim, "launching-none");
    let first = request(&store, &world, ask("first")).unwrap().0;
    assert!(is_started(&first.state), "{first:?}");
    sim.tick(SHOWS_WITHIN + 1);
    let second = request(&store, &world, ask("second")).unwrap().0;
    assert!(is_started(&second.state), "the Computer says that none work: {second:?}");
    assert_eq!(sim.began(), 2);
    assert_eq!(places::held_in(&dir), Some(0), "no place was made for either");
}

#[test]
fn each_thread_is_counted_once_from_its_launch_so_the_limit_is_filled_and_no_more_and_a_place_that_frees_is_not_lost() {
    let sim = alone(2);
    let scratch = Scratch::new("launching-two");
    let dir = scratch.create().to_path_buf();
    let world = Counting { sim: &sim, dir: dir.clone() };
    let store = store(&sim, "launching-two");
    let places = Places::new(dir.clone(), || Some(2));
    let first = request(&store, &world, ask("first")).unwrap().0;
    assert!(is_started(&first.state), "{first:?}");
    let first_thread = places.for_a_launch();
    assert!(first_thread.is_some());
    // One Thread works, and the limit is two: the next start fits, and is counted once with its own Thread, though the ledger has it too.
    sim.tick(30);
    let second = request(&store, &world, ask("second")).unwrap().0;
    assert!(is_started(&second.state), "{second:?}");
    let second_thread = places.for_a_launch();
    assert!(second_thread.is_some());
    assert_eq!(places::held_in(&dir), Some(2));
    // Both Threads are at work and neither has begun a turn: the third finds the limit reached, as the Computer counts it.
    sim.tick(30);
    let third = request(&store, &world, ask("third")).unwrap().0;
    assert_eq!(third.state, State::Waiting, "{third:?}");
    assert!(third.reasons.contains(&(None, Why::HostFull { working: 2, limit: 2 })), "{:?}", third.reasons);
    assert_eq!(sim.began(), 2);
    // The first Thread ends: there is room for exactly one, and the pass that finds it starts the third.
    drop(first_thread);
    sim.tick(AFTER_THE_PAUSE);
    tick(&store, &world).unwrap();
    assert!(is_started(&state_of(&store, &third.id)), "{:?}", state_of(&store, &third.id));
    assert_eq!(sim.began(), 3);
    drop(second_thread);
}
