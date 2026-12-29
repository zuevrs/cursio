//! Work that waits says why and for which Computer; what was true when a place was held is looked at again before the start goes (the Computer may have filled, been taken back or moved to
//! another commit in the meantime); and work that was taken back is never started.

use super::super::drive::{Ask, Computers, Sent, cancel, request, tick};
use super::super::facts::{FRESH, Facts};
use super::super::judge::{Allowance, Why};
use super::super::ledger::{Fault, Sending, State, id_from};
use super::super::words;
use crate::testkit::dispatch_sim::{Sim, ask, store};
use std::sync::Mutex;

/// What is done to the simulated world once.
type Hook<'a> = Box<dyn FnOnce() + Send + 'a>;

/// A world that does something to the simulated one right after the `n`th look at a Computer: the way a Computer changes between a look and the start that was decided from it.
struct Racy<'a> {
    sim: &'a Sim,
    looks: Mutex<u32>,
    hooks: Mutex<Vec<(u32, Hook<'a>)>>,
}

impl<'a> Racy<'a> {
    fn new(sim: &'a Sim) -> Racy<'a> {
        Racy { sim, looks: Mutex::new(0), hooks: Mutex::new(Vec::new()) }
    }

    fn after_look(&self, number: u32, hook: impl FnOnce() + Send + 'a) {
        self.hooks.lock().unwrap().push((number, Box::new(hook)));
    }
}

impl Computers for Racy<'_> {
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
        let facts = self.sim.look(computer, ask);
        if computer == Some("devbox") {
            let number = {
                let mut looks = self.looks.lock().unwrap();
                *looks += 1;
                *looks
            };
            let hook = {
                let mut hooks = self.hooks.lock().unwrap();
                hooks.iter().position(|(at, _)| *at == number).map(|at| hooks.remove(at).1)
            };
            if let Some(hook) = hook {
                hook();
            }
        }
        facts
    }

    fn send(&self, sending: &Sending) -> Sent {
        self.sim.send(sending)
    }
}

/// A world with this Computer full and devbox free, so that the work is held on devbox.
fn devbox_only() -> Sim {
    let sim = Sim::new();
    sim.add("devbox", 2);
    sim.with(None, |host| {
        host.working = Some(1);
        host.limit = Some(1);
    });
    sim
}

#[test]
fn work_that_waits_says_why_for_each_computer_and_which_one_could_take_it() {
    let sim = Sim::new();
    sim.add("devbox", 1).add("mini", 1);
    sim.with(None, |host| {
        host.working = Some(1);
        host.limit = Some(1);
    });
    sim.with(Some("devbox"), |host| host.up = false);
    sim.with(Some("mini"), |host| host.working = Some(0));
    sim.with(Some("mini"), |host| host.limit = Some(1));
    sim.with(Some("mini"), |host| host.working = Some(1));
    let store = store(&sim, "why");
    let placed = request(&store, &sim, ask("a")).unwrap().0;
    assert_eq!(placed.state, State::Waiting);
    let line = words::line(&placed);
    assert!(line.contains("this computer: it is at its limit of Threads at work (1 of 1)"), "{line}");
    assert!(line.contains("devbox: could not be reached"), "{line}");
    assert!(line.contains("mini: it is at its limit of Threads at work"), "{line}");
}

#[test]
fn a_computer_that_filled_between_the_look_and_the_start_is_not_sent_to() {
    let sim = devbox_only();
    let store = store(&sim, "filled");
    let world = Racy::new(&sim);
    // After the first look at devbox the clock moves on (so that the second look is asked) and devbox fills.
    world.after_look(1, || {
        sim.tick(10);
        sim.with(Some("devbox"), |host| {
            host.working = Some(2);
            host.limit = Some(2);
        });
    });
    let placed = request(&store, &world, ask("a")).unwrap().0;
    assert_eq!(sim.began(), 0, "nothing was sent to a Computer that is full now");
    assert_eq!(placed.state, State::Waiting, "{placed:?}");
    assert!(placed.reasons.iter().any(|(name, why)| name.as_deref() == Some("devbox") && *why == Why::HostFull { working: 2, limit: 2 }), "{:?}", placed.reasons);
}

#[test]
fn a_computer_taken_back_between_the_look_and_the_start_is_not_sent_to() {
    let sim = devbox_only();
    let store = store(&sim, "revoked");
    let world = Racy::new(&sim);
    world.after_look(1, || {
        sim.tick(10);
        sim.take_back("devbox");
    });
    let placed = request(&store, &world, ask("a")).unwrap().0;
    assert_eq!(sim.began(), 0);
    assert_eq!(placed.state, State::Waiting);
    assert_eq!(placed.reasons, vec![(Some("devbox".to_string()), Why::NotAllowed)]);
}

#[test]
fn a_commit_that_moved_between_the_look_and_the_start_is_not_sent_to() {
    let sim = devbox_only();
    let store = store(&sim, "moved");
    let world = Racy::new(&sim);
    world.after_look(1, || {
        sim.tick(10);
        sim.with(Some("devbox"), |host| {
            host.folders[0].seen = super::super::facts::Seen::Repo { first: crate::testkit::dispatch_sim::FIRST.to_string(), head: "newer".to_string(), dirty: false };
        });
    });
    let placed = request(&store, &world, ask("a")).unwrap().0;
    assert_eq!(sim.began(), 0);
    assert!(matches!(placed.reasons.first(), Some((_, Why::Revision { .. }))), "{:?}", placed.reasons);
}

#[test]
fn a_look_right_before_the_start_that_took_longer_than_a_decision_trusts_sends_nothing_and_the_next_pass_asks_again() {
    let sim = devbox_only();
    let store = store(&sim, "slow-recheck");
    let world = Racy::new(&sim);
    // The look that chose devbox is old enough for the start to ask again, and that second look takes longer than what a Computer says is trusted: it is as old as the look took when the
    // start is decided, and a Computer is not taken for free on what it said that long ago.
    world.after_look(1, || sim.tick(10));
    world.after_look(2, || sim.tick(FRESH + 5));
    let placed = request(&store, &world, ask("a")).unwrap().0;
    assert_eq!(sim.began(), 0, "nothing was sent on an answer that old");
    assert_eq!(placed.state, State::Waiting, "{placed:?}");
    assert_eq!(placed.reasons, vec![(Some("devbox".to_string()), Why::Stale { seconds: FRESH + 5 })]);
    assert_eq!(sim.of(Some("devbox"), |host| host.sent.clone()), Vec::<String>::new());
    // The next pass asks again, finds devbox as it is, and the work begins there once.
    sim.tick(60);
    tick(&store, &sim).unwrap();
    let after = store.read().unwrap().get(&placed.id).unwrap().state.clone();
    assert!(matches!(after, State::Started { computer: Some(ref name), .. } if name == "devbox"), "{after:?}");
    assert_eq!((sim.began(), sim.of(Some("devbox"), |host| host.sent.clone())), (1, vec![placed.id.clone()]));
}

#[test]
fn work_taken_back_after_a_place_was_held_is_not_started() {
    let sim = devbox_only();
    let store = store(&sim, "taken-back");
    let world = Racy::new(&sim);
    let id = id_from(7, "a");
    let kept = store.clone();
    world.after_look(1, || sim.tick(10));
    world.after_look(2, move || {
        // The person takes it back after the place is held and while it is looked at again.
        assert!(matches!(cancel(&kept, &id), Ok(State::Cancelled { .. })));
    });
    let placed = request(&store, &world, ask("a")).unwrap().0;
    assert_eq!(sim.began(), 0, "a start that was taken back is never made");
    assert!(matches!(placed.state, State::Cancelled { .. }), "{placed:?}");
}

#[test]
fn work_taken_back_while_it_waits_is_never_started_when_a_place_frees() {
    let sim = Sim::new();
    sim.add("devbox", 1);
    sim.with(None, |host| {
        host.working = Some(1);
        host.limit = Some(1);
    });
    sim.with(Some("devbox"), |host| host.working = Some(1));
    sim.with(Some("devbox"), |host| host.limit = Some(1));
    let store = store(&sim, "cancel-waiting");
    let placed = request(&store, &sim, ask("a")).unwrap().0;
    assert_eq!(placed.state, State::Waiting);
    assert!(matches!(cancel(&store, &placed.id), Ok(State::Cancelled { .. })));
    sim.with(Some("devbox"), |host| host.working = Some(0));
    sim.tick(60);
    tick(&store, &sim).unwrap();
    assert_eq!(sim.began(), 0);
    assert!(matches!(store.read().unwrap().get(&placed.id).unwrap().state, State::Cancelled { .. }));
}

#[test]
fn work_that_was_sent_or_started_is_not_taken_back() {
    let sim = Sim::new();
    sim.add("devbox", 1);
    let store = store(&sim, "no-cancel");
    let placed = request(&store, &sim, ask("a")).unwrap().0;
    assert!(matches!(placed.state, State::Started { .. }));
    let error = cancel(&store, &placed.id).unwrap_err();
    assert!(matches!(error, Fault::Cannot { .. }), "{error:?}");
    assert!(error.to_string().contains("started on this computer"), "{error}");
    assert!(matches!(cancel(&store, "dsp-nothing"), Err(Fault::Unknown(_))));
}

#[test]
fn taking_back_what_is_over_is_no_fault_and_changes_nothing() {
    let sim = Sim::new();
    sim.add("devbox", 1);
    sim.with(None, |host| host.agent.as_mut().unwrap().found = false);
    sim.with(Some("devbox"), |host| host.agent.as_mut().unwrap().found = false);
    let store = store(&sim, "over");
    let refused = request(&store, &sim, ask("a")).unwrap().0;
    assert!(matches!(refused.state, State::Refused { .. }));
    assert_eq!(cancel(&store, &refused.id).unwrap(), refused.state);
}
