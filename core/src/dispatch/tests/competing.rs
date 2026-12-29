//! Work that competes for the places of two Computers: what a Computer said before another start went there is not taken for room, each request is sent to one Computer only and with its own model
//! and key, a success that comes late for a start that was held changes nothing, a refusal that comes late ends it as refused and frees its place, and what comes back of two workers is told to their
//! Manager by the Computer each began on. Computers are simulated
//! one by one (`testkit::dispatch_sim`); nothing here starts an agent or reaches a network.

use super::super::ACK_WAIT;
use super::super::drive::{Ask, Computers, Sent, Told, request, tick};
use super::super::facts::{Doing, FRESH, Facts};
use super::super::judge::{Allowance, Why};
use super::super::ledger::{Assignment, Request, Sending, State, Store};
use super::super::real::start_args;
use crate::testkit::dispatch_sim::{Sim, Start, ask, hold_a_place, store};
use std::sync::Mutex;

fn state_of(store: &Store, id: &str) -> State {
    store.read().unwrap().get(id).unwrap().state.clone()
}

/// The Computer that a worker began on, or none while it has not.
fn began_on(state: &State) -> Option<&str> {
    match state {
        State::Started { computer, .. } => Some(computer.as_deref().unwrap_or("this computer")),
        _ => None,
    }
}

/// Time passes in steps, each with a pass of the driver, as a window's timer or `cursio agent dispatch run` would make them.
fn pass_through(sim: &Sim, store: &Store, steps: &[u64]) {
    for seconds in steps {
        sim.tick(*seconds);
        tick(store, sim).unwrap();
    }
}

/// A request of the Manager in pane 7 for work on `model`, as `--model` asks for it.
fn on_model(key: &str, model: &str) -> Request {
    let mut asking = ask(key);
    asking.need.model = Some(model.to_string());
    asking.order.model = Some(model.to_string());
    asking
}

/// Whether the words of a start have `option` followed by `value`.
fn says(args: &[String], option: &str, value: &str) -> bool {
    args.windows(2).any(|pair| pair[0] == option && pair[1] == value)
}

/// A world that keeps every start that was sent, and whose look at `alpha` can take a while.
struct Watched<'a> {
    sim: &'a Sim,
    sent: Mutex<Vec<Sending>>,
    /// How many seconds the clock of the simulated world goes on during a look at alpha.
    alpha_takes: u64,
}

impl<'a> Watched<'a> {
    fn new(sim: &'a Sim) -> Watched<'a> {
        Watched { sim, sent: Mutex::new(Vec::new()), alpha_takes: 0 }
    }
}

impl Computers for Watched<'_> {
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
        if computer == Some("alpha") {
            self.sim.tick(self.alpha_takes);
        }
        facts
    }

    fn send(&self, sending: &Sending) -> Sent {
        self.sent.lock().unwrap().push(sending.clone());
        self.sim.send(sending)
    }
}

/// This Computer full, `alpha` with a limit of one Thread at work and none at work yet (the Thread of a start has not begun a turn, so it is not counted there), and `beta` with no limit.
fn alpha_has_room_for_one() -> Sim {
    let sim = Sim::new();
    sim.add("alpha", 4).add("beta", 4);
    sim.with(None, |host| {
        host.working = Some(1);
        host.limit = Some(1);
    });
    sim.with(Some("alpha"), |host| host.limit = Some(1));
    sim
}

#[test]
fn a_computer_at_its_limit_with_one_start_is_not_taken_for_room_by_the_next_request() {
    let sim = alpha_has_room_for_one();
    let store = store(&sim, "same-second");
    let first = request(&store, &sim, ask("first")).unwrap().0;
    // The same second: alpha still says that none of its Threads work, for the one that the first start made has not begun a turn.
    let second = request(&store, &sim, ask("second")).unwrap().0;
    assert_eq!(began_on(&first.state), Some("alpha"), "{first:?}");
    assert_eq!(began_on(&second.state), Some("beta"), "{second:?}");
    assert_eq!(sim.of(Some("alpha"), |host| host.sent.clone()), vec![first.id.clone()]);
    assert_eq!(sim.of(Some("beta"), |host| host.sent.clone()), vec![second.id.clone()]);
}

#[test]
fn nor_a_moment_later_while_the_program_of_that_start_has_not_taken_its_place() {
    let sim = alpha_has_room_for_one();
    let store = store(&sim, "moment-later");
    let first = request(&store, &sim, ask("first")).unwrap().0;
    // Two seconds on, the look at alpha is newer than the answer to the first start, and alpha still says that none of its Threads work: the program of the first has not taken its place yet.
    sim.tick(2);
    let second = request(&store, &sim, ask("second")).unwrap().0;
    assert_eq!(began_on(&first.state), Some("alpha"), "{first:?}");
    assert_eq!(began_on(&second.state), Some("beta"), "{second:?}");
    assert_eq!(sim.of(Some("alpha"), |host| host.sent.clone()), vec![first.id.clone()]);
    assert_eq!(sim.of(Some("beta"), |host| host.sent.clone()), vec![second.id.clone()]);
}

#[test]
fn two_works_that_wait_for_the_one_place_that_freed_are_not_both_started_by_the_pass_that_finds_it() {
    let sim = Sim::new();
    sim.add("alpha", 4);
    for name in [None, Some("alpha")] {
        sim.with(name, |host| {
            host.working = Some(1);
            host.limit = Some(1);
        });
    }
    let store = store(&sim, "one-pass");
    let first = request(&store, &sim, ask("first")).unwrap().0;
    sim.tick(1);
    let second = request(&store, &sim, ask("second")).unwrap().0;
    assert_eq!((first.state.clone(), second.state.clone()), (State::Waiting, State::Waiting));
    // The Thread that works on alpha stops: there is room for one, and the pass that finds it has two works to place and asks alpha once for both.
    sim.with(Some("alpha"), |host| host.working = Some(0));
    sim.tick(60);
    tick(&store, &sim).unwrap();
    let (first, second) = (state_of(&store, &first.id), state_of(&store, &second.id));
    assert_eq!(began_on(&first), Some("alpha"), "the one that waited longer takes the place: {first:?}");
    assert_eq!(second, State::Waiting, "and nothing is left for the other: {second:?}");
    assert_eq!(sim.began(), 1);
}

#[test]
fn requests_that_come_at_once_fill_the_limit_of_a_computer_and_no_more() {
    let sim = Sim::new();
    sim.add("alpha", 8);
    sim.with(None, |host| {
        host.working = Some(1);
        host.limit = Some(1);
    });
    sim.with(Some("alpha"), |host| host.limit = Some(2));
    let store = store(&sim, "at-once");
    let placed: Vec<Assignment> = std::thread::scope(|scope| {
        let handles: Vec<_> = (0..6)
            .map(|number| {
                let (store, sim) = (&store, &sim);
                scope.spawn(move || request(store, sim, ask(&format!("worker-{number}"))).unwrap().0)
            })
            .collect();
        handles.into_iter().map(|handle| handle.join().unwrap()).collect()
    });
    let started = placed.iter().filter(|item| matches!(item.state, State::Started { .. })).count();
    assert_eq!(started, 2, "alpha lets two Threads work at once: {:?}", placed.iter().map(|item| item.state.clone()).collect::<Vec<_>>());
    assert_eq!(sim.began(), 2);
    assert_eq!(store.read().unwrap().ours_on(Some("alpha"), None), 2);
    for item in placed.iter().filter(|item| item.state == State::Waiting) {
        assert!(item.reasons.contains(&(Some("alpha".to_string()), Why::HostFull { working: 2, limit: 2 })), "{:?}", item.reasons);
    }
}

#[test]
fn what_a_computer_said_before_a_look_that_took_long_is_not_room_and_the_next_pass_asks_again() {
    let sim = Sim::new();
    sim.add("alpha", 1).add("beta", 1);
    sim.with(None, |host| {
        host.working = Some(1);
        host.limit = Some(1);
    });
    let store = store(&sim, "slow-look");
    // A look at alpha takes longer than a decision trusts what it was told: what every Computer said at the start of the pass has grown old with it.
    let slow = Watched { alpha_takes: FRESH + 5, ..Watched::new(&sim) };
    let placed = request(&store, &slow, ask("a")).unwrap().0;
    assert_eq!(placed.state, State::Waiting, "{placed:?}");
    assert_eq!(sim.began(), 0, "nothing was sent on what was said that long ago");
    for name in [None, Some("alpha"), Some("beta")] {
        assert!(placed.reasons.iter().any(|(computer, why)| computer.as_deref() == name && matches!(why, Why::Stale { .. })), "{name:?}: {:?}", placed.reasons);
    }
    pass_through(&sim, &store, &[60]);
    assert_eq!(began_on(&state_of(&store, &placed.id)), Some("alpha"), "the next pass asked again, and the work went to the first that fits");
    assert_eq!(sim.began(), 1);
}

#[test]
fn each_request_goes_to_one_computer_and_is_started_there_with_its_own_model_and_key() {
    let sim = Sim::new();
    sim.add("alpha", 2).add("beta", 2);
    sim.with(None, |host| {
        host.working = Some(1);
        host.limit = Some(1);
    });
    // Each says the models that a Thread of its own said: the work that names one goes to a Computer that offers it.
    sim.with(Some("alpha"), |host| host.agent.as_mut().unwrap().models = Some(vec!["fast".to_string()]));
    sim.with(Some("beta"), |host| host.agent.as_mut().unwrap().models = Some(vec!["deep".to_string()]));
    let store = store(&sim, "models");
    let world = Watched::new(&sim);
    let deep = request(&store, &world, on_model("deep-one", "deep")).unwrap().0;
    let fast = request(&store, &world, on_model("fast-one", "fast")).unwrap().0;
    assert_eq!(began_on(&deep.state), Some("beta"), "{deep:?}");
    assert_eq!(began_on(&fast.state), Some("alpha"), "{fast:?}");
    let sent = world.sent.lock().unwrap().clone();
    assert_eq!(sent.len(), 2, "one start for each request: {sent:?}");
    for (item, machine, model) in [(&deep, "beta", "deep"), (&fast, "alpha", "fast")] {
        let ours: Vec<&Sending> = sent.iter().filter(|sending| sending.id == item.id).collect();
        assert_eq!(ours.len(), 1, "{} was sent once", item.id);
        let args = start_args(ours[0]);
        assert!(says(&args, "--machine", machine), "{args:?}");
        assert!(says(&args, "--model", model), "{args:?}");
        assert!(says(&args, "--idem", &item.id), "{args:?}");
    }
    assert_eq!(sim.of(Some("alpha"), |host| host.sent.clone()), vec![fast.id.clone()], "the other Computer was never sent it");
    assert_eq!(sim.of(Some("beta"), |host| host.sent.clone()), vec![deep.id.clone()]);
}

#[test]
fn a_success_that_comes_late_for_a_start_that_was_held_changes_neither_it_nor_the_work_that_went_to_the_other_computer() {
    let sim = Sim::new();
    sim.add("alpha", 1).add("beta", 1);
    sim.with(None, |host| {
        host.working = Some(1);
        host.limit = Some(1);
    });
    let store = store(&sim, "late-success");
    // A program wrote the start for alpha down as sent and made it, and is a long while in hearing the answer (the machine slept in between).
    let held = hold_a_place(&sim, &store, "first");
    let sending = store.change(|ledger, now| Ok(ledger.mark_sent(&held, now))).unwrap().expect("the place was held");
    assert_eq!(sending.computer.as_deref(), Some("alpha"));
    let late = sim.send(&sending);
    assert_eq!(late, Sent::Pane(10));
    pass_through(&sim, &store, &[ACK_WAIT + 2]);
    assert!(matches!(state_of(&store, &held), State::Unknown { .. }), "no answer was written for longer than the wait: it is held for the person");
    // The next work finds the place on alpha held and goes to beta, whose first worker has the pane number that the one on alpha has.
    let next = request(&store, &sim, ask("second")).unwrap().0;
    assert!(matches!(state_of(&store, &next.id), State::Started { computer: Some(ref name), pane: 10, .. } if name == "beta"), "{next:?}");
    // The success of the first comes now.
    store
        .change(|ledger, now| {
            ledger.result(&held, late, now);
            Ok(())
        })
        .unwrap();
    assert!(matches!(state_of(&store, &held), State::Unknown { computer: Some(ref name), .. } if name == "alpha"), "an answer to a start that is held is dropped");
    assert!(matches!(state_of(&store, &next.id), State::Started { computer: Some(ref name), pane: 10, .. } if name == "beta"), "and it is not taken for the pane of the same number on beta");
    pass_through(&sim, &store, &[60, 3_600]);
    assert_eq!(sim.of(Some("alpha"), |host| host.sent.clone()), vec![held.clone()], "one start, to the Computer that was chosen for it");
    assert_eq!(sim.of(Some("beta"), |host| host.sent.clone()), vec![next.id.clone()]);
    assert_eq!((sim.of(Some("alpha"), |host| host.began.len()), sim.of(Some("beta"), |host| host.began.len())), (1, 1));
    let ledger = store.read().unwrap();
    assert_eq!((ledger.ours_on(Some("alpha"), None), ledger.ours_on(Some("beta"), None)), (1, 1));
}

#[test]
fn a_refusal_that_comes_late_for_a_start_that_was_held_ends_it_once_and_leaves_the_work_that_went_to_the_other_computer() {
    let sim = Sim::new();
    sim.add("alpha", 1).add("beta", 1);
    sim.with(None, |host| {
        host.working = Some(1);
        host.limit = Some(1);
    });
    let said = "refused: this Manager may not start agents on alpha";
    sim.with(Some("alpha"), |host| host.start = Start::Refuses(said.to_string()));
    let store = store(&sim, "late-refusal");
    // A program wrote the start for alpha down as sent and made it. alpha said no, and the program is a long while in hearing it: the link to alpha fell, and the machine slept in between.
    let scout = hold_a_place(&sim, &store, "scout");
    let sending = store.change(|ledger, now| Ok(ledger.mark_sent(&scout, now))).unwrap().expect("the place was held");
    assert_eq!(sending.computer.as_deref(), Some("alpha"));
    let refusal = sim.send(&sending);
    assert_eq!(refusal, Sent::Refused(said.to_string()));
    sim.with(Some("alpha"), |host| {
        host.up = false;
        host.why_down = "ssh: connect timed out".to_string();
    });
    pass_through(&sim, &store, &[ACK_WAIT + 2]);
    assert!(matches!(state_of(&store, &scout), State::Unknown { computer: Some(ref name), .. } if name == "alpha"), "no answer was written for longer than the wait: it is held for the person");
    // The next work finds alpha out of reach and its place held, and goes to beta, which takes it.
    let builder = request(&store, &sim, ask("builder")).unwrap().0;
    assert!(matches!(state_of(&store, &builder.id), State::Started { computer: Some(ref name), pane: 10, .. } if name == "beta"), "{builder:?}");
    // alpha is reachable again, and its refusal comes, and comes again when the acknowledgement of the first is lost: one end, and the place that was held for it is free.
    sim.with(Some("alpha"), |host| host.up = true);
    for _ in 0..2 {
        store
            .change(|ledger, now| {
                ledger.result(&scout, refusal.clone(), now);
                Ok(())
            })
            .unwrap();
        assert_eq!(state_of(&store, &scout), State::Refused { why: said.to_string() });
        let ledger = store.read().unwrap();
        assert_eq!((ledger.ours_on(Some("alpha"), None), ledger.ours_on(Some("beta"), None)), (0, 1), "nothing began on alpha, and the work on beta keeps its place");
    }
    assert!(matches!(state_of(&store, &builder.id), State::Started { computer: Some(ref name), pane: 10, .. } if name == "beta"), "the work on beta is as it was");
    // The freed place is there for the next work, which alpha takes as the first of the two.
    sim.with(Some("alpha"), |host| host.start = Start::Works);
    let tester = request(&store, &sim, ask("tester")).unwrap().0;
    assert!(matches!(state_of(&store, &tester.id), State::Started { computer: Some(ref name), pane: 10, .. } if name == "alpha"), "{tester:?}");
    // The work on beta ends, and its result is handed to the Manager, whose pane does not take it the first time (the acknowledgement is lost): it is handed over again, and taken once.
    let beat = || {
        sim.tick(15);
        tick(&store, &sim).unwrap();
    };
    beat();
    assert_eq!(sim.handed_over(), 0, "at work, nothing is wanted of anyone");
    sim.with(Some("beta"), |host| host.worker_says(10, Doing::Finished, Some("Done: the tests pass.")));
    sim.tells.lock().unwrap().push_back(Told::Refused("it waits for its user".to_string()));
    beat();
    assert_eq!((sim.handed_over(), sim.told().len()), (1, 0), "it was handed over and not taken");
    for _ in 0..8 {
        beat();
    }
    let told = sim.told();
    assert_eq!((sim.handed_over(), told.len()), (2, 1), "it was handed over again, and taken once: {told:?}");
    assert_eq!(told[0].0, 7, "only the Manager that handed the work out is told");
    for part in ["builder", "beta", "Done: the tests pass."] {
        assert!(told[0].1.contains(part), "{part}: {}", told[0].1);
    }
    for part in ["scout", "tester", "alpha"] {
        assert!(!told[0].1.contains(part), "{part} is another work's: {}", told[0].1);
    }
    // One start for each work that was sent, none for the one that was refused, and no place held but the one that runs.
    assert_eq!(sim.of(Some("alpha"), |host| host.sent.clone()), vec![scout.clone(), tester.id.clone()], "alpha was sent each of its two once");
    assert_eq!(sim.of(Some("beta"), |host| host.sent.clone()), vec![builder.id.clone()], "and beta only the one that it took");
    assert_eq!((sim.of(Some("alpha"), |host| host.began.len()), sim.of(Some("beta"), |host| host.began.len())), (1, 1));
    let ledger = store.read().unwrap();
    assert_eq!((ledger.ours_on(Some("alpha"), None), ledger.ours_on(Some("beta"), None)), (1, 0), "the one that runs on alpha, and nothing for the one that ended on beta");
    let relay = ledger.get(&builder.id).unwrap().relay.as_ref().expect("a worker on another Computer is followed");
    assert_eq!((relay.told, relay.lost, relay.notice.is_none()), (1, 0, true));
    assert_eq!(state_of(&store, &scout), State::Refused { why: said.to_string() }, "and the refused one is as it was");
}

#[test]
fn workers_with_one_pane_number_on_two_computers_are_told_to_their_manager_each_by_its_own_computer_and_once() {
    let sim = Sim::new();
    sim.add("alpha", 1).add("beta", 1);
    sim.with(None, |host| {
        host.working = Some(1);
        host.limit = Some(1);
    });
    let store = store(&sim, "same-pane");
    let reviewer = request(&store, &sim, ask("reviewer")).unwrap().0;
    let builder = request(&store, &sim, ask("builder")).unwrap().0;
    let (reviewer_at, builder_at) = (state_of(&store, &reviewer.id), state_of(&store, &builder.id));
    let (Some("alpha"), Some("beta")) = (began_on(&reviewer_at), began_on(&builder_at)) else { panic!("{reviewer_at:?} {builder_at:?}") };
    let (State::Started { pane: on_alpha, .. }, State::Started { pane: on_beta, .. }) = (&reviewer_at, &builder_at) else { panic!("{reviewer_at:?} {builder_at:?}") };
    assert_eq!(on_alpha, on_beta, "both Computers number the panes of their workers from the same place");
    let pane = *on_alpha;
    let pane_said = pane.to_string();
    let beat = || {
        sim.tick(15);
        tick(&store, &sim).unwrap();
    };
    beat();
    assert_eq!(sim.handed_over(), 0, "at work, nothing is wanted of anyone");
    sim.with(Some("alpha"), |host| host.worker_says(pane, Doing::Asking, Some("Which branch?")));
    sim.with(Some("beta"), |host| host.worker_says(pane, Doing::Finished, Some("Done: the tests pass.")));
    // The Manager's pane takes the first line and does not take the second.
    sim.tells.lock().unwrap().extend([Told::Delivered, Told::Refused("it waits for its user".to_string())]);
    beat();
    let told = sim.told();
    assert_eq!(told.len(), 1, "{told:?}");
    assert_eq!(told[0].0, 7, "only the Manager that handed the work out is told");
    for part in ["reviewer", "alpha", pane_said.as_str(), "Which branch?", "--machine alpha"] {
        assert!(told[0].1.contains(part), "{part}: {}", told[0].1);
    }
    for part in ["builder", "beta", "Done: the tests pass."] {
        assert!(!told[0].1.contains(part), "{part} is the other worker's: {}", told[0].1);
    }
    assert_eq!(sim.handed_over(), 2, "the second was handed over and not taken");
    // The one that was not taken is handed over again once its time has come, and the one that was taken is not handed over again.
    for _ in 0..8 {
        beat();
    }
    let told = sim.told();
    assert_eq!(told.len(), 2, "{told:?}");
    for part in ["builder", "beta", pane_said.as_str(), "Done: the tests pass.", "--machine beta"] {
        assert!(told[1].1.contains(part), "{part}: {}", told[1].1);
    }
    for part in ["reviewer", "alpha", "Which branch?"] {
        assert!(!told[1].1.contains(part), "{part} is the other worker's: {}", told[1].1);
    }
    assert_eq!(sim.handed_over(), 3);
    let ledger = store.read().unwrap();
    for id in [&reviewer.id, &builder.id] {
        let relay = ledger.get(id).unwrap().relay.as_ref().expect("a worker on another Computer is followed");
        assert_eq!((relay.told, relay.lost, relay.notice.is_none()), (1, 0, true), "{id}");
    }
}
