//! What a Manager is told is handed over to the Manager that asked for the work, and to no other pane that has its number: the notices of one pass are handed over one after the other, and the session
//! server may be started again (another run, the numbers of its panes begin again) after the pass began and between two hand-overs. The Computers and the Manager's session server are simulated;
//! nothing here runs a program or reaches a network.

use super::super::drive::{Ask, Computers, Sent, Told, request, tick};
use super::super::facts::{Doing, Facts};
use super::super::judge::Allowance;
use super::super::ledger::{Assignment, Sending, State, Store};
use crate::testkit::dispatch_sim::{Sim, ask, store as ledger_for};
use std::sync::Mutex;

/// When something happens in a pass, counted from the moment that it was planned.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Moment {
    /// After the nth hand-over to a Manager.
    Told(u32),
    /// When the nth question whether the Managers' panes are still there is asked.
    Closed(u32),
}

/// The Computers of `Sim` with this Computer's session server in a run, and the Manager's pane of number 7 in every run: a line that is handed over is typed into the pane of that number in the run
/// that the server is in at that moment, unless the line is for a Manager of another run, as `World::tell` sees to it over the very conversation that hands the line over.
struct Server<'a> {
    far: &'a Sim,
    run: Mutex<Option<u64>>,
    /// The run that each line was typed in, the pane, and the line.
    typed: Mutex<Vec<(u64, u32, String)>>,
    hooks: Mutex<Vec<(Moment, Hook<'a>)>>,
    /// How many hand-overs and how many questions whether a pane is closed there were since the last plan.
    counts: Mutex<(u32, u32)>,
}

type Hook<'a> = Box<dyn FnOnce(&Server<'a>) + Send + 'a>;

impl<'a> Server<'a> {
    fn in_run(far: &'a Sim, run: u64) -> Server<'a> {
        Server { far, run: Mutex::new(Some(run)), typed: Mutex::new(Vec::new()), hooks: Mutex::new(Vec::new()), counts: Mutex::new((0, 0)) }
    }

    /// Does `hook` at `moment`, counted from now.
    fn at(&self, moment: Moment, hook: impl FnOnce(&Server<'a>) + Send + 'a) {
        self.hooks.lock().unwrap().push((moment, Box::new(hook)));
        *self.counts.lock().unwrap() = (0, 0);
    }

    /// The session server is started again: another run, in which the pane of number 7 is another pane.
    fn start_again(&self, run: u64) {
        *self.run.lock().unwrap() = Some(run);
    }

    fn reach(&self, moment: Moment) {
        let hook = {
            let mut hooks = self.hooks.lock().unwrap();
            hooks.iter().position(|(planned, _)| *planned == moment).map(|at| hooks.remove(at).1)
        };
        if let Some(hook) = hook {
            hook(self);
        }
    }

    fn typed(&self) -> Vec<(u64, u32, String)> {
        self.typed.lock().unwrap().clone()
    }
}

impl Computers for Server<'_> {
    fn allowed(&self) -> Vec<Allowance> {
        self.far.allowed()
    }

    fn cap(&self) -> u32 {
        self.far.cap()
    }

    fn elsewhere(&self, manager: u32) -> u32 {
        self.far.elsewhere(manager)
    }

    fn closed(&self, _managers: &[u32]) -> Vec<u32> {
        let asked = {
            let mut counts = self.counts.lock().unwrap();
            counts.1 += 1;
            counts.1
        };
        self.reach(Moment::Closed(asked));
        // A pane of the number 7 is there in every run.
        Vec::new()
    }

    fn look(&self, computer: Option<&str>, ask: &Ask<'_>) -> Facts {
        self.far.look(computer, ask)
    }

    fn send(&self, sending: &Sending) -> Sent {
        self.far.send(sending)
    }

    fn tell(&self, manager: u32, run: Option<u64>, text: &str) -> Told {
        let now = *self.run.lock().unwrap();
        let came = match now.and_then(|now| Told::of_another_run(run, now)) {
            Some(gone) => gone,
            None => self.far.tell(manager, run, text),
        };
        if let (Told::Delivered, Some(now)) = (&came, now) {
            self.typed.lock().unwrap().push((now, manager, text.to_string()));
        }
        let told = {
            let mut counts = self.counts.lock().unwrap();
            counts.0 += 1;
            counts.0
        };
        self.reach(Moment::Told(told));
        came
    }

    fn session_run(&self) -> Option<u64> {
        *self.run.lock().unwrap()
    }
}

/// This Computer full and devbox with room, so that what the Manager hands out begins on devbox.
fn devbox_has_room(sim: &Sim) {
    sim.add("devbox", 3);
    sim.with(None, |host| {
        host.working = Some(1);
        host.limit = Some(1);
    });
}

/// One beat of the timer: a quarter of a minute goes by, and the steps of a placement go through the ledger.
fn beat(sim: &Sim, world: &Server<'_>, store: &Store) {
    sim.tick(15);
    tick(store, world).unwrap();
}

fn pane_of(placed: &Assignment) -> u32 {
    let State::Started { computer: Some(_), pane, .. } = placed.state else { panic!("{placed:?}") };
    pane
}

fn item(store: &Store, id: &str) -> Assignment {
    store.read().unwrap().get(id).unwrap().clone()
}

/// The Manager in the pane 7 of run 100 handed out two workers, which began on devbox, and the first beat has bound them. Their panes, and what is needed to see them again.
fn two_workers(name: &str) -> (Sim, Store, Vec<Assignment>, [u32; 2]) {
    let sim = Sim::new();
    devbox_has_room(&sim);
    let store = ledger_for(&sim, name);
    let world = Server::in_run(&sim, 100);
    let first = request(&store, &world, ask("a")).unwrap().0;
    let second = request(&store, &world, ask("b")).unwrap().0;
    let panes = [pane_of(&first), pane_of(&second)];
    assert_eq!((first.manager_server, second.manager_server), (Some(100), Some(100)));
    beat(&sim, &world, &store);
    drop(world);
    (sim, store, vec![first, second], panes)
}

/// Both workers end, and say so in the same beat: both notices are claimed together by one pass.
fn both_end(sim: &Sim, panes: [u32; 2]) {
    sim.with(Some("devbox"), |host| {
        host.worker_says(panes[0], Doing::Finished, Some("done a"));
        host.worker_says(panes[1], Doing::Finished, Some("done b"));
    });
}

#[test]
fn the_notices_of_one_pass_are_all_handed_over_while_the_server_stays_in_its_run() {
    let (sim, store, items, panes) = two_workers("same-run");
    let world = Server::in_run(&sim, 100);
    both_end(&sim, panes);
    beat(&sim, &world, &store);
    let typed = world.typed();
    assert_eq!(typed.len(), 2, "{typed:?}");
    assert!(typed.iter().all(|(run, pane, _)| (*run, *pane) == (100, 7)), "{typed:?}");
    for (placed, said) in items.iter().zip(["done a", "done b"]) {
        let relay = item(&store, &placed.id).relay.unwrap();
        assert_eq!((relay.told, relay.notice, relay.ended), (1, None, None), "{said}");
    }
}

#[test]
fn a_server_started_again_between_two_notices_of_one_pass_hands_the_second_to_nobody() {
    let (sim, store, items, panes) = two_workers("between-two");
    let world = Server::in_run(&sim, 100);
    both_end(&sim, panes);
    // After the first notice is handed over to the Manager of run 100 the server is started again: the pane of the number 7 is another Thread's, which never asked for this work.
    world.at(Moment::Told(1), |server| server.start_again(200));
    beat(&sim, &world, &store);
    let typed = world.typed();
    assert_eq!(typed.len(), 1, "{typed:?}");
    assert_eq!(typed[0].0, 100, "the one that was typed was handed over before the server was started again");
    assert!(typed[0].2.contains("done a"), "{typed:?}");
    let (first, second) = (item(&store, &items[0].id).relay.unwrap(), item(&store, &items[1].id).relay.unwrap());
    assert_eq!((first.told, first.notice), (1, None));
    assert_eq!((second.told, second.notice), (0, None), "it is not kept to be handed over again: nobody is left to hear it");
    assert!(second.ended.as_deref().is_some_and(|why| why.contains("session")), "the following ended, and says why: {:?}", second.ended);
    // And nothing is typed later, whatever the beats bring.
    for _ in 0..4 {
        beat(&sim, &world, &store);
    }
    assert_eq!(world.typed().len(), 1);
    assert_eq!(sim.began(), 2, "nothing was started again");
    assert!(items.iter().all(|placed| matches!(item(&store, &placed.id).state, State::Over { .. })), "the workers are left as they ended");
}

#[test]
fn a_server_started_again_after_the_check_of_the_pass_and_before_the_hand_over_hands_the_notice_to_nobody() {
    let sim = Sim::new();
    devbox_has_room(&sim);
    let store = ledger_for(&sim, "after-the-check");
    let world = Server::in_run(&sim, 100);
    let placed = request(&store, &world, ask("w")).unwrap().0;
    let pane = pane_of(&placed);
    beat(&sim, &world, &store);
    sim.with(Some("devbox"), |host| host.worker_says(pane, Doing::Asking, Some("Which branch?")));
    // The pass begins in run 100, where there is nothing of an earlier run to let go of, and the server is started again when the hand-over asks whether the Manager is still there.
    world.at(Moment::Closed(2), |server| server.start_again(200));
    beat(&sim, &world, &store);
    assert!(world.typed().is_empty(), "{:?}", world.typed());
    let relay = item(&store, &placed.id).relay.unwrap();
    assert_eq!((relay.told, relay.notice), (0, None));
    assert!(relay.ended.as_deref().is_some_and(|why| why.contains("session")), "{:?}", relay.ended);
}

#[test]
fn a_notice_that_was_let_go_of_while_the_hand_over_before_it_went_on_is_not_handed_over() {
    let (sim, store, items, panes) = two_workers("let-go-of");
    let world = Server::in_run(&sim, 100);
    both_end(&sim, panes);
    // Another program finds the Manager closed while this one is handing the first notice over: what it let go of is not handed to anyone.
    world.at(Moment::Told(1), |_| {
        store
            .change(|ledger, _| {
                ledger.relay_close(&[7]);
                Ok(())
            })
            .unwrap()
    });
    beat(&sim, &world, &store);
    assert_eq!(sim.handed_over(), 1, "the second claim was looked at again and was no longer held");
    let second = item(&store, &items[1].id).relay.unwrap();
    assert_eq!((second.told, second.notice), (0, None));
    assert!(second.ended.as_deref().is_some_and(|why| why.contains("closed")), "{:?}", second.ended);
}

#[test]
fn a_notice_that_was_refused_is_handed_over_again_in_its_run_and_to_nobody_after_the_server_was_started_again() {
    for restart in [false, true] {
        let sim = Sim::new();
        devbox_has_room(&sim);
        let store = ledger_for(&sim, &format!("refused-then-{restart}"));
        let world = Server::in_run(&sim, 100);
        let placed = request(&store, &world, ask("w")).unwrap().0;
        let pane = pane_of(&placed);
        beat(&sim, &world, &store);
        sim.tells.lock().unwrap().extend([Told::Refused("it waits for its user".to_string())]);
        sim.with(Some("devbox"), |host| host.worker_says(pane, Doing::Asking, Some("Which branch?")));
        beat(&sim, &world, &store);
        assert_eq!((sim.handed_over(), world.typed().len()), (1, 0), "the first hand-over was not taken");
        assert_eq!(item(&store, &placed.id).relay.unwrap().notice.map(|notice| notice.tries), Some(1), "it stands to be handed over again");
        if restart {
            world.start_again(200);
        }
        for _ in 0..4 {
            beat(&sim, &world, &store);
        }
        let relay = item(&store, &placed.id).relay.unwrap();
        if restart {
            assert!(world.typed().is_empty(), "{:?}", world.typed());
            assert!(relay.ended.as_deref().is_some_and(|why| why.contains("session")), "{:?}", relay.ended);
        } else {
            assert_eq!(world.typed().iter().map(|(run, ..)| *run).collect::<Vec<_>>(), [100], "handed over again, once");
            assert_eq!((relay.told, relay.notice, relay.ended), (1, None, None));
        }
    }
}

#[test]
fn a_hand_over_to_a_manager_is_made_for_the_run_that_it_asked_in_and_for_no_other_where_that_is_known() {
    assert_eq!(Told::of_another_run(Some(100), 100), None, "the same run");
    assert!(matches!(Told::of_another_run(Some(100), 200), Some(Told::Gone(why)) if why.contains("session")), "another run");
    assert_eq!(Told::of_another_run(None, 200), None, "not knowing is not another run");
}
