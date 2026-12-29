//! A Manager is a pane of one run of the session server, and what it asked for is its own and no other pane's that has its number in a later run: what is told of its work is handed over to it and to
//! nobody else (the notices of one pass are handed over one after the other, and the server may be started again after the pass began and between two hand-overs), and its key, its cap, the panes
//! it started and what an agent may see of the ledger are the Manager's of that run. Work that says no run goes by the number alone. The Computers and the Manager's session server are simulated;
//! nothing here runs a program or reaches a network.

mod computer_names;
mod two_computers;

use super::super::drive::{Ask, Computers, Sent, Told, request, tick};
use super::super::facts::{Doing, Facts};
use super::super::judge::Allowance;
use super::super::ledger::{Assignment, Fault, Order, Request, Sending, State, Store};
use super::super::shown;
use crate::testkit::dispatch_sim::{Sim, Start, ask, order, store as ledger_for};
use std::sync::Mutex;

/// When something happens in a pass, counted from the moment that it was planned.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Moment {
    /// After the nth hand-over to a Manager.
    Told(u32),
    /// When the nth question whether the Managers' panes are still there is asked.
    Closed(u32),
    /// When the nth Computer has been looked at: a look may take long, and what a pass decided before it may be out of date after it.
    Looked(u32),
    /// When the nth start is about to be made: the program that makes it has not asked its session server for the Manager's number yet.
    Sent(u32),
}

/// How often each kind of moment was reached since the last plan.
#[derive(Default)]
struct Counts {
    told: u32,
    closed: u32,
    looked: u32,
    sent: u32,
}

/// The Computers of `Sim` with this Computer's session server in a run, and the Manager's pane of number 7 in every run: a line that is handed over is typed into the pane of that number in the run
/// that the server is in at that moment, unless the line is for a Manager of another run, as `World::tell` sees to it over the very conversation that hands the line over.
struct Server<'a> {
    far: &'a Sim,
    run: Mutex<Option<u64>>,
    /// The run that each line was typed in, the pane, and the line.
    typed: Mutex<Vec<(u64, u32, String)>>,
    hooks: Mutex<Vec<(Moment, Hook<'a>)>>,
    counts: Mutex<Counts>,
}

type Hook<'a> = Box<dyn FnOnce(&Server<'a>) + Send + 'a>;

impl<'a> Server<'a> {
    fn in_run(far: &'a Sim, run: u64) -> Server<'a> {
        Server { far, run: Mutex::new(Some(run)), typed: Mutex::new(Vec::new()), hooks: Mutex::new(Vec::new()), counts: Mutex::new(Counts::default()) }
    }

    /// Does `hook` at `moment`, counted from now.
    fn at(&self, moment: Moment, hook: impl FnOnce(&Server<'a>) + Send + 'a) {
        self.hooks.lock().unwrap().push((moment, Box::new(hook)));
        *self.counts.lock().unwrap() = Counts::default();
    }

    /// The session server is started again: another run, in which the pane of number 7 is another pane.
    fn start_again(&self, run: u64) {
        *self.run.lock().unwrap() = Some(run);
    }

    /// The session server cannot say which run it is in.
    fn forget_run(&self) {
        *self.run.lock().unwrap() = None;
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
            counts.closed += 1;
            counts.closed
        };
        self.reach(Moment::Closed(asked));
        // A pane of the number 7 is there in every run.
        Vec::new()
    }

    fn look(&self, computer: Option<&str>, ask: &Ask<'_>) -> Facts {
        let mut facts = self.far.look(computer, ask);
        // This Computer's panes are listed by the very session server that the Manager is a pane of, and say which run it is in (`World::look`); the simulated Computer keeps a run of its own.
        if computer.is_none() && !ask.panes.is_empty() {
            facts.server = *self.run.lock().unwrap();
        }
        let looked = {
            let mut counts = self.counts.lock().unwrap();
            counts.looked += 1;
            counts.looked
        };
        self.reach(Moment::Looked(looked));
        facts
    }

    fn send(&self, sending: &Sending) -> Sent {
        let sent = {
            let mut counts = self.counts.lock().unwrap();
            counts.sent += 1;
            counts.sent
        };
        self.reach(Moment::Sent(sent));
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
            counts.told += 1;
            counts.told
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

/// The pane that a start on this Computer began as.
fn here_pane(placed: &Assignment) -> u32 {
    let State::Started { computer: None, pane, .. } = placed.state else { panic!("{placed:?}") };
    pane
}

#[test]
fn a_key_is_the_managers_own_and_the_pane_that_has_its_number_after_a_restart_is_not_that_manager() {
    let sim = Sim::new();
    devbox_has_room(&sim);
    let store = ledger_for(&sim, "key-after-restart");
    let world = Server::in_run(&sim, 100);
    let (first, new) = request(&store, &world, ask("w")).unwrap();
    assert!(new);
    // The same Manager of the same run asks again with its key, and is given the one it made; the same key for other work is refused.
    let (again, new) = request(&store, &world, ask("w")).unwrap();
    assert_eq!((new, &again.id), (false, &first.id));
    let other_work = Request { order: Order { words: vec!["codex".to_string()], ..order("w") }, ..ask("w") };
    assert!(matches!(request(&store, &world, other_work.clone()), Err(Fault::KeyUsed(id)) if id == first.id));
    // The session server is started again, and the pane that has the number 7 now asks with the same key: it is not given what the Manager of the run before asked for.
    world.start_again(200);
    let (second, new) = request(&store, &world, ask("w")).unwrap();
    assert!(new, "the work of another Manager was given as the answer: {second:?}");
    assert_ne!(second.id, first.id);
    assert_eq!((first.manager_server, second.manager_server), (Some(100), Some(200)));
    assert_eq!(sim.began(), 2, "the work of the pane that asked now began, and nothing began twice");
    // Its key is its own: the same key for other work is refused to it as it is to any Manager, and the same work is the one it made.
    assert!(matches!(request(&store, &world, other_work), Err(Fault::KeyUsed(id)) if id == second.id));
    assert_eq!(request(&store, &world, ask("w")).unwrap().0.id, second.id);
    let ledger = store.read().unwrap();
    assert_eq!(ledger.by_key(7, Some(100), "w").map(|item| &item.id), Some(&first.id));
    assert_eq!(ledger.by_key(7, Some(200), "w").map(|item| &item.id), Some(&second.id));
    assert!(ledger.by_key(8, Some(200), "w").is_none(), "another number is another Manager");
}

#[test]
fn work_with_no_run_written_down_is_found_by_its_managers_key_and_number_alone() {
    let sim = Sim::new();
    devbox_has_room(&sim);
    let store = ledger_for(&sim, "key-no-run");
    let world = Server::in_run(&sim, 100);
    world.forget_run();
    let (first, _) = request(&store, &world, ask("w")).unwrap();
    assert_eq!(first.manager_server, None, "the server could not say its run, so none is written down");
    // The run is known when the Manager asks again: what has none goes by the number, as it always did, and the same is true the other way round.
    world.start_again(200);
    let (again, new) = request(&store, &world, ask("w")).unwrap();
    assert_eq!((new, &again.id), (false, &first.id));
    world.forget_run();
    let (second, _) = request(&store, &world, ask("x")).unwrap();
    world.start_again(300);
    assert_eq!(request(&store, &world, ask("x")).unwrap().0.id, second.id);
}

#[test]
fn the_workers_of_a_manager_of_an_earlier_run_do_not_count_against_the_cap_of_the_pane_that_has_its_number_now() {
    let sim = Sim::new();
    devbox_has_room(&sim);
    *sim.cap.lock().unwrap() = 1;
    let store = ledger_for(&sim, "cap-after-restart");
    let world = Server::in_run(&sim, 100);
    let first = request(&store, &world, ask("a")).unwrap().0;
    assert!(matches!(first.state, State::Started { .. }), "{first:?}");
    let held = request(&store, &world, ask("b")).unwrap().0;
    assert_eq!(held.state, State::Waiting, "the Manager of this run is held to its cap");
    // The server is started again: the pane that has the number 7 has no worker of its own, and is held to the cap by the ones that it starts.
    world.start_again(200);
    let third = request(&store, &world, ask("c")).unwrap().0;
    assert!(matches!(third.state, State::Started { .. }), "the worker of the Manager of the run before holds the cap of another: {third:?}");
    let fourth = request(&store, &world, ask("d")).unwrap().0;
    assert_eq!(fourth.state, State::Waiting, "and it is held to the cap by its own worker");
}

#[test]
fn work_with_no_run_written_down_counts_against_the_cap_of_any_manager_of_its_number() {
    let sim = Sim::new();
    devbox_has_room(&sim);
    *sim.cap.lock().unwrap() = 1;
    let store = ledger_for(&sim, "cap-no-run");
    let world = Server::in_run(&sim, 100);
    world.forget_run();
    assert!(matches!(request(&store, &world, ask("a")).unwrap().0.state, State::Started { .. }));
    // It may be this Manager's worker, and the cap is held to by what a Manager may have, not by what it can prove.
    world.start_again(200);
    assert_eq!(request(&store, &world, ask("b")).unwrap().0.state, State::Waiting);
}

#[test]
fn the_panes_that_a_manager_of_an_earlier_run_started_here_are_not_counted_for_the_pane_that_has_its_number_now() {
    let sim = Sim::new();
    // This Computer has room, so what is asked begins here (the person must have allowed some Computer, and this one is looked at first).
    sim.add("devbox", 3);
    let store = ledger_for(&sim, "local-panes");
    let world = Server::in_run(&sim, 100);
    let first = request(&store, &world, ask("a")).unwrap().0;
    world.start_again(200);
    let second = request(&store, &world, ask("b")).unwrap().0;
    let (before, now) = (here_pane(&first), here_pane(&second));
    let ledger = store.read().unwrap();
    assert_eq!(ledger.local_panes_of(7, Some(200)), [now], "the panes of the run before are not listed by the server any more");
    assert_eq!(ledger.local_panes_of(7, Some(100)), [before]);
    assert_eq!(ledger.local_panes_of(7, None), [before, now], "where the run is not known, by the number alone");
    assert!(ledger.local_panes_of(8, Some(200)).is_empty(), "another number is another Manager");
}

#[test]
fn an_agents_pane_sees_and_takes_back_only_the_work_of_its_own_pane_of_this_run_and_a_person_sees_all() {
    let sim = Sim::new();
    devbox_has_room(&sim);
    let store = ledger_for(&sim, "who-may-see");
    let world = Server::in_run(&sim, 100);
    let earlier = request(&store, &world, ask("a")).unwrap().0;
    world.start_again(200);
    let mine = request(&store, &world, ask("b")).unwrap().0;
    let another = request(&store, &world, Request { manager: 8, ..ask("c") }).unwrap().0;
    world.forget_run();
    let unwritten = request(&store, &world, ask("d")).unwrap().0;
    assert_eq!((earlier.manager_server, mine.manager_server, unwritten.manager_server), (Some(100), Some(200), None));
    // A person's shell has no pane: it sees and takes back every assignment, of every run.
    for placed in [&earlier, &mine, &another, &unwritten] {
        assert!(placed.is_for(None, Some(200)) && placed.is_for(None, None), "{placed:?}");
    }
    // The pane 7 of run 200: what it handed out, and what has no run written down (by the number); not what the pane 7 of run 100 handed out, and not another Manager's.
    assert_eq!([&earlier, &mine, &another, &unwritten].map(|placed| placed.is_for(Some(7), Some(200))), [false, true, false, true]);
    // The pane 7 of run 100 still sees its own.
    assert_eq!([&earlier, &mine, &another, &unwritten].map(|placed| placed.is_for(Some(7), Some(100))), [true, false, false, true]);
    // Where the run of the pane cannot be asked, it is the number alone, as it always was.
    assert_eq!([&earlier, &mine, &another, &unwritten].map(|placed| placed.is_for(Some(7), None)), [true, true, false, true]);
    assert_eq!([&earlier, &mine, &another, &unwritten].map(|placed| placed.is_for(Some(8), Some(200))), [false, false, true, false]);
}

/// This Computer and devbox both full, so that what the Manager hands out waits.
fn both_full(sim: &Sim) {
    sim.add("devbox", 3);
    for name in [None, Some("devbox")] {
        sim.with(name, |host| {
            host.working = Some(1);
            host.limit = Some(1);
        });
    }
}

#[test]
fn a_start_is_not_made_for_a_manager_whose_session_ended_while_the_computers_were_looked_at() {
    // What the server could say of its run when the Manager asked, and whether it is started again while the Computers are looked at.
    for (case, known, restart) in [("same run", true, false), ("started again", true, true), ("no run written down", false, true)] {
        let sim = Sim::new();
        both_full(&sim);
        let store = ledger_for(&sim, &format!("start-{case}"));
        let world = Server::in_run(&sim, 100);
        if !known {
            world.forget_run();
        }
        let placed = request(&store, &world, ask("w")).unwrap().0;
        assert_eq!(placed.state, State::Waiting, "{case}");
        // devbox is freed and the next pass takes the work to it. The looks that decide it take long, and the session server is started again while they do.
        sim.with(Some("devbox"), |host| host.working = Some(0));
        sim.tick(120);
        if restart {
            world.at(Moment::Looked(1), |server| server.start_again(200));
        }
        tick(&store, &world).unwrap();
        let now = item(&store, &placed.id);
        let ended = known && restart;
        if ended {
            assert_eq!(sim.began(), 0, "{case}: a start was made for the pane that has the number 7 now: {now:?}");
            assert!(matches!(&now.state, State::Refused { why } if why.contains("session")), "{case}: {now:?}");
        } else {
            assert_eq!(sim.began(), 1, "{case}: {now:?}");
            assert!(matches!(now.state, State::Started { computer: Some(_), .. }), "{case}: {now:?}");
        }
        // Whatever the beats bring, nothing is made later.
        for _ in 0..3 {
            beat(&sim, &world, &store);
        }
        assert_eq!(sim.began(), if ended { 0 } else { 1 }, "{case}");
    }
}

#[test]
fn the_roster_of_a_pane_is_the_starts_of_the_manager_that_is_that_pane_in_the_run_of_the_session_server() {
    let sim = Sim::new();
    both_full(&sim);
    let store = ledger_for(&sim, "roster");
    let world = Server::in_run(&sim, 100);
    let earlier = request(&store, &world, ask("a")).unwrap().0;
    world.start_again(200);
    let mine = request(&store, &world, ask("b")).unwrap().0;
    let another = request(&store, &world, Request { manager: 8, ..ask("c") }).unwrap().0;
    world.forget_run();
    let unwritten = request(&store, &world, ask("d")).unwrap().0;
    let rows = shown::rows_of(&store.read().unwrap().items);
    assert_eq!(rows.len(), 4, "all of them wait");
    let of = |pane: u32, run: Option<u64>| shown::rows_for(&rows, pane, run).map(|row| row.id.clone()).collect::<Vec<_>>();
    // The pane 7 of run 200: what it asked for, and what says no run (by the number); not what the pane 7 of run 100 asked for, and not another Manager's.
    assert_eq!(of(7, Some(200)), [mine.id.clone(), unwritten.id.clone()]);
    assert_eq!(of(7, Some(100)), [earlier.id.clone(), unwritten.id.clone()]);
    // Where the window cannot say which run it is in, it is the number alone, as it always was.
    assert_eq!(of(7, None), [earlier.id, mine.id, unwritten.id]);
    assert_eq!(of(8, Some(200)), [another.id]);
}

#[test]
fn a_local_worker_of_an_earlier_run_is_not_kept_at_work_by_the_pane_that_has_its_number_now() {
    // What the session server could say of its run when the Manager asked, whether it is started again before the next beat, and whether the worker's own pane ends in its run.
    let cases = [("same run", true, false, false), ("started again", true, true, false), ("no run written down", false, true, false), ("ends in its run", true, false, true)];
    for (case, known, restart, ends) in cases {
        let sim = Sim::new();
        // This Computer has room, so that the work begins here, in a pane of the very session server that the Manager is a pane of.
        sim.add("devbox", 3);
        let store = ledger_for(&sim, &format!("local-reap-{case}"));
        let world = Server::in_run(&sim, 100);
        if !known {
            world.forget_run();
        }
        let placed = request(&store, &world, ask("w")).unwrap().0;
        let pane = here_pane(&placed);
        if restart {
            // The session server is started again: a pane that has the number of the worker's is another pane, and it is at work (the simulated Computer lists the number as it listed the worker's).
            world.start_again(200);
        }
        if ends {
            sim.with(None, |host| host.worker_ends(pane, 0));
        }
        beat(&sim, &world, &store);
        let now = item(&store, &placed.id);
        if ends || (known && restart) {
            assert!(matches!(now.state, State::Over { computer: None, pane: over, .. } if over == pane), "{case}: the worker is over, and its place is free: {now:?}");
        } else {
            assert!(matches!(now.state, State::Started { computer: None, .. }), "{case}: {now:?}");
        }
    }
}

/// The session server is in `run` from now on (none: it cannot say which).
fn be_in(server: &Server<'_>, run: Option<u64>) {
    match run {
        Some(run) => server.start_again(run),
        None => server.forget_run(),
    }
}

/// A start that is made while the session server may be started again: where the work begins, which pane asks for it, and the run that the server is in when the Manager asks, when the program that
/// makes the start asks for it (the looks are over) and after the start was made (none: it cannot say).
struct Race {
    name: &'static str,
    here: bool,
    manager: u32,
    asked: Option<u64>,
    before: Option<u64>,
    after: Option<u64>,
    refused: bool,
    held: bool,
}

impl Race {
    fn here(name: &'static str, asked: Option<u64>, before: Option<u64>, after: Option<u64>, held: bool) -> Race {
        Race { name, here: true, manager: 7, asked, before, after, refused: false, held }
    }
}

#[test]
fn a_start_made_here_while_the_session_server_was_started_again_is_held_for_the_person_and_never_made_again() {
    let races = [
        Race::here("it stays in its run", Some(100), Some(100), Some(100), false),
        Race::here("it is started again", Some(100), Some(100), Some(200), true),
        Race::here("it cannot say its run after", Some(100), Some(100), None, false),
        Race::here("no run was written down", None, Some(100), Some(200), true),
        Race::here("it could not be asked before", Some(100), None, Some(200), true),
        // A start for no Manager is a child of no pane; one on another Computer carries no pane of this one's, and the run that its own server is in is never the Manager's; and one that was refused
        // began nothing, so that there is no worker to be held.
        Race { manager: 0, ..Race::here("no Manager asked", None, Some(100), Some(200), false) },
        Race { here: false, ..Race::here("on devbox, it is started again", Some(250), Some(250), Some(300), false) },
        Race { refused: true, ..Race::here("it is refused, and the server is started again", Some(100), Some(100), Some(200), false) },
    ];
    for Race { name, here, manager, asked, before, after, refused, held } in races {
        let sim = Sim::new();
        if here {
            sim.add("devbox", 3);
        } else {
            devbox_has_room(&sim);
        }
        let place = (!here).then_some("devbox");
        if refused {
            sim.with(place, |host| host.start = Start::Refuses("six workers are at work".to_string()));
        }
        let store = ledger_for(&sim, &format!("send-{name}"));
        let world = Server::in_run(&sim, 100);
        be_in(&world, asked);
        world.at(Moment::Looked(1), move |server| be_in(server, before));
        world.at(Moment::Sent(1), move |server| be_in(server, after));
        let placed = request(&store, &world, Request { manager, ..ask("w") }).unwrap().0;
        if refused {
            assert!(matches!(&placed.state, State::Refused { .. }), "{name}: it began nothing, and that is a clean no: {placed:?}");
        } else if held {
            assert!(
                matches!(&placed.state, State::Unknown { computer: None, why, .. } if why.contains("started again")),
                "{name}: the worker may be a child of the pane that has the number 7 now, and it is not the Manager's to follow: {placed:?}"
            );
        } else {
            assert!(matches!(&placed.state, State::Started { computer, .. } if computer.as_deref() == place), "{name}: {placed:?}");
        }
        // It was made once (or refused once), whatever the beats bring it is not made again, and a place that it holds is kept until the person lets go of it.
        for _ in 0..3 {
            beat(&sim, &world, &store);
        }
        assert_eq!((sim.began(), sim.of(place, |host| host.sent.len())), (usize::from(!refused), 1), "{name}");
        assert_eq!(item(&store, &placed.id).state.place(), (!refused).then_some(place), "{name}");
    }
}
