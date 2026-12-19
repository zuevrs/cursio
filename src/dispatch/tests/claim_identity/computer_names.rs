//! A Computer is the machine that the settings name, and the settings find a machine however its name is written in capitals. The same machine as `Mini` and as `mini` is one Computer for the ledger too:
//! what is held there counts against the one limit that the person gave it, a place is not let go of because the name is written another way, and the end of its work frees the place of the next.
//! Simulated Computers only: nothing is started anywhere.

use crate::dispatch::drive::{Ask, Computers, Sent, Told, request, tick};
use crate::dispatch::facts::Facts;
use crate::dispatch::judge::Allowance;
use crate::dispatch::ledger::{Inputs, Looks, Rechecked, Sending, State, Store};
use crate::testkit::dispatch_sim::{Sim, ask, hold_a_place, store};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, Ordering};

/// The person writes the name of an allowed Computer another way.
fn write_name(sim: &Sim, from: &str, to: &str) {
    for allowance in sim.allowed.lock().unwrap().iter_mut().filter(|allowance| allowance.name == from) {
        allowance.name = to.to_string();
    }
}

/// How many workers of the Computer `name` are at work.
fn at_work(sim: &Sim, name: &str) -> usize {
    sim.of(Some(name), |host| host.workers.iter().filter(|worker| worker.ended.is_none()).count())
}

fn state(store: &Store, id: &str) -> State {
    store.read().unwrap().get(id).unwrap().state.clone()
}

#[test]
fn a_computer_written_another_way_is_one_machine_for_its_limit_and_for_the_place_that_its_work_frees() {
    let sim = Sim::new();
    sim.add("Mini", 1).add("mini2", 1);
    sim.with(None, |host| {
        host.working = Some(1);
        host.limit = Some(1);
    });
    let store = store(&sim, "case-limit");
    let first = request(&store, &sim, ask("a")).unwrap().0;
    let State::Started { computer: Some(name), pane, .. } = &first.state else { panic!("{first:?}") };
    assert_eq!(name, "Mini");
    let pane = *pane;
    // The person writes the name another way while its worker is at work. It is the same machine, and it is at its one worker: the next goes to the other machine, whose name only begins
    // as this one does, and the ones after it wait.
    write_name(&sim, "Mini", "mini");
    let second = request(&store, &sim, ask("b")).unwrap().0;
    assert!(matches!(&second.state, State::Started { computer: Some(name), .. } if name == "mini2"), "{second:?}");
    let third = request(&store, &sim, ask("c")).unwrap().0;
    let fourth = request(&store, &sim, ask("d")).unwrap().0;
    assert_eq!((third.state.clone(), fourth.state.clone()), (State::Waiting, State::Waiting));
    for seconds in [20, 60, 300] {
        sim.tick(seconds);
        tick(&store, &sim).unwrap();
        assert_eq!((state(&store, &third.id), state(&store, &fourth.id)), (State::Waiting, State::Waiting), "both machines are at their limit");
    }
    assert_eq!((sim.began(), at_work(&sim, "Mini"), at_work(&sim, "mini2")), (2, 1, 1));
    // Its worker ends: the place is freed, and exactly one of the two that wait is given it, the one that waited longer, under the name as it is written now.
    sim.with(Some("Mini"), |host| host.worker_ends(pane, 0));
    sim.tick(120);
    tick(&store, &sim).unwrap();
    assert!(matches!(state(&store, &first.id), State::Over { .. }), "{:?}", state(&store, &first.id));
    assert!(matches!(state(&store, &third.id), State::Started { computer: Some(ref name), .. } if name == "mini"), "{:?}", state(&store, &third.id));
    assert_eq!(state(&store, &fourth.id), State::Waiting);
    assert_eq!((sim.began(), at_work(&sim, "Mini"), at_work(&sim, "mini2")), (3, 1, 1), "one place was freed and one was given");
}

#[test]
fn a_worker_on_this_computer_is_not_counted_against_a_named_computer() {
    let sim = Sim::new();
    sim.add("Mini", 1);
    let store = store(&sim, "case-here");
    let first = request(&store, &sim, ask("a")).unwrap().0;
    assert!(matches!(first.state, State::Started { computer: None, .. }), "{first:?}");
    // This Computer is at its limit now. `Mini` has none of ours: the work goes there, and the next one waits for it.
    sim.with(None, |host| {
        host.working = Some(1);
        host.limit = Some(1);
    });
    let second = request(&store, &sim, ask("b")).unwrap().0;
    assert!(matches!(&second.state, State::Started { computer: Some(name), .. } if name == "Mini"), "{second:?}");
    assert_eq!(request(&store, &sim, ask("c")).unwrap().0.state, State::Waiting);
}

/// The Computers, and a person who writes the name of `Mini` another way, with other folders, at the moment that a pass has looked at everything and is about to hold a place. It keeps what
/// it was asked to look in, for each Computer.
struct Renaming<'a> {
    sim: &'a Sim,
    to: &'a str,
    folders: &'a str,
    asked: AtomicU32,
    looks: Mutex<Vec<(Option<String>, Vec<String>)>>,
}

impl Computers for Renaming<'_> {
    fn allowed(&self) -> Vec<Allowance> {
        self.sim.allowed()
    }

    fn cap(&self) -> u32 {
        self.sim.cap()
    }

    fn elsewhere(&self, manager: u32) -> u32 {
        if self.asked.fetch_add(1, Ordering::SeqCst) == 0 {
            write_name(self.sim, "Mini", self.to);
            self.sim.allowed.lock().unwrap().iter_mut().filter(|allowance| allowance.name == self.to).for_each(|allowance| allowance.folders = vec![self.folders.to_string()]);
            // What was said of the Computers is older than a second look is trusted for by the time that the start is about to be made.
            self.sim.tick(6);
        }
        self.sim.elsewhere(manager)
    }

    fn look(&self, computer: Option<&str>, ask: &Ask<'_>) -> Facts {
        self.looks.lock().unwrap().push((computer.map(str::to_string), ask.folders.to_vec()));
        self.sim.look(computer, ask)
    }

    fn send(&self, sending: &Sending) -> Sent {
        self.sim.send(sending)
    }

    fn tell(&self, manager: u32, run: Option<u64>, text: &str) -> Told {
        self.sim.tell(manager, run, text)
    }
}

#[test]
fn a_place_held_on_a_computer_follows_its_name_written_in_other_capitals_and_no_other_machine() {
    for (written, folders, same_machine) in [("mini", "/work/app", true), ("minimal", "/other", false)] {
        let sim = Sim::new();
        sim.add("Mini", 2);
        sim.with(None, |host| {
            host.working = Some(1);
            host.limit = Some(1);
        });
        let store = store(&sim, "case-held");
        let world = Renaming { sim: &sim, to: written, folders, asked: AtomicU32::new(0), looks: Mutex::new(Vec::new()) };
        let placed = request(&store, &world, ask("a")).unwrap().0;
        // The last look at `Mini` is the one that the start is made after, with the settings as they are then.
        let (_, looked_in) = world.looks.lock().unwrap().iter().rev().find(|(name, _)| name.as_deref() == Some("Mini")).cloned().expect("the place was looked at again");
        if same_machine {
            // It is the machine that is allowed, written with other capitals: it is looked in under its own folders and still allowed, so the start goes out once, where the place was held.
            assert!(matches!(&placed.state, State::Started { computer: Some(name), .. } if name == "Mini"), "{written}: {placed:?}");
            assert_eq!((sim.began(), sim.of(Some("Mini"), |host| host.sent.clone())), (1, vec![placed.id.clone()]), "{written}");
            assert_eq!(looked_in, [folders], "{written}");
        } else {
            // Another machine that is allowed now is not this one: the folders that are allowed there are not looked in here, and nothing is sent.
            assert_eq!(placed.state, State::Waiting, "{written}: {placed:?}");
            assert_eq!((sim.began(), sim.of(Some("Mini"), |host| host.sent.len())), (0, 0), "{written}");
            assert!(looked_in.is_empty(), "{written}: looked in {looked_in:?}");
        }
    }
}

#[test]
fn a_place_held_on_a_computer_is_let_go_of_when_only_another_machine_is_allowed_now() {
    let sim = Sim::new();
    sim.add("Mini", 2);
    sim.with(None, |host| {
        host.working = Some(1);
        host.limit = Some(1);
    });
    let store = store(&sim, "case-taken-back");
    let id = hold_a_place(&sim, &store, "a");
    // The person takes `Mini` back and allows a machine whose name has the same letters in it and goes on: the place is let go of, and nothing is sent.
    let before = sim.allowed();
    let said = sim.look(Some("Mini"), &Ask { folders: &before[0].folders, agent: "claude", panes: &[] }).said_at(sim.now.load(Ordering::SeqCst));
    sim.take_back("Mini");
    sim.add("minimal", 2);
    let (allowed, looks) = (sim.allowed(), Looks { here: None, there: [("Mini".to_string(), said)].into_iter().collect() });
    let held = store.change(|ledger, now| Ok(ledger.recheck(&id, &Inputs { now, allowed: &allowed, looks: &looks, cap: 6, elsewhere: 0 }))).unwrap();
    assert!(matches!(held, Rechecked::Released), "{held:?}");
    assert_eq!(state(&store, &id), State::Waiting);
    assert_eq!(sim.began(), 0);
}
