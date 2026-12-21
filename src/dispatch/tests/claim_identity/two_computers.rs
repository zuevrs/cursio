//! One request for a place anywhere, followed through two Computers that may take it: what the first says and what it comes to, who holds the place, what the answer of the start is, and what the Manager
//! is told when it asks again with its key. Other passes of the ledger (the window's timer, the Manager's retry, a person's look at the assignment, a taking back) go through it while one pass waits
//! for a Computer, a pass is held up for longer than a place is held, and the Computers fail the way real ones do. Simulated Computers only: nothing is started anywhere.

use crate::dispatch::drive::{Ask, Computers, Seen, Sent, Told, cancel, place, request, tick};
use crate::dispatch::facts::{AgentFacts, Facts, Seen as Found};
use crate::dispatch::judge::Allowance;
use crate::dispatch::ledger::{Fault, Inputs, Looks, Rechecked, Sending, State, Store, id_from, random_id};
use crate::dispatch::{ACK_WAIT, LEASE};
use crate::testkit::dispatch_sim::{FIRST, HEAD, Sim, Start, ask, hold_a_place, store};
use std::sync::atomic::Ordering;
use std::sync::{Mutex, mpsc};
use std::time::Duration;

/// Where in one pass something else happens, counted from the moment that it was planned.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Moment {
    /// The nth time that the pass asks how many of the Manager's workers are at work elsewhere: the last question before it looks again at the place that it holds.
    Elsewhere(u32),
    /// The nth start that is about to be made.
    Send(u32),
    /// The nth time that the pass asks for the run of the session server: the last question before it writes the start down as sent.
    Run(u32),
    /// The nth question of any kind that the pass asks of the world.
    Call(u32),
}

#[derive(Clone, Copy)]
enum Kind {
    Elsewhere,
    Send,
    Run,
    Other,
}

#[derive(Default)]
struct Counts {
    elsewhere: u32,
    send: u32,
    run: u32,
    call: u32,
}

type Hook<'a> = Box<dyn FnOnce(&Cut<'a>) + Send + 'a>;

/// The simulated Computers, with other passes that cut in at planned moments of the pass that is going on, and a look at everything at every question that a pass asks.
struct Cut<'a> {
    sim: &'a Sim,
    counts: Mutex<Counts>,
    hooks: Mutex<Vec<(Moment, Hook<'a>)>>,
    watch: Option<Box<dyn Fn(&str) + Send + Sync + 'a>>,
}

impl<'a> Cut<'a> {
    fn new(sim: &'a Sim) -> Cut<'a> {
        Cut { sim, counts: Mutex::new(Counts::default()), hooks: Mutex::new(Vec::new()), watch: None }
    }

    /// Does `hook` at `moment`, once.
    fn at(&self, moment: Moment, hook: impl FnOnce(&Cut<'a>) + Send + 'a) {
        self.hooks.lock().unwrap().push((moment, Box::new(hook)));
    }

    fn reach(&self, kind: Kind, what: &str) {
        let (own, call) = {
            let mut counts = self.counts.lock().unwrap();
            counts.call += 1;
            let own = match kind {
                Kind::Elsewhere => {
                    counts.elsewhere += 1;
                    counts.elsewhere
                }
                Kind::Send => {
                    counts.send += 1;
                    counts.send
                }
                Kind::Run => {
                    counts.run += 1;
                    counts.run
                }
                Kind::Other => 0,
            };
            (own, counts.call)
        };
        if let Some(watch) = &self.watch {
            watch(&format!("{call}: {what}"));
        }
        let hook = {
            let mut hooks = self.hooks.lock().unwrap();
            let wanted = |moment: &Moment| match (kind, moment) {
                (Kind::Elsewhere, Moment::Elsewhere(n)) | (Kind::Send, Moment::Send(n)) | (Kind::Run, Moment::Run(n)) => *n == own,
                (_, Moment::Call(n)) => *n == call,
                _ => false,
            };
            hooks.iter().position(|(moment, _)| wanted(moment)).map(|at| hooks.remove(at).1)
        };
        if let Some(hook) = hook {
            hook(self);
            if let Some(watch) = &self.watch {
                watch("what the other pass did is over");
            }
        }
    }
}

impl Computers for Cut<'_> {
    fn allowed(&self) -> Vec<Allowance> {
        self.reach(Kind::Other, "allowed");
        self.sim.allowed()
    }

    fn cap(&self) -> u32 {
        self.reach(Kind::Other, "cap");
        self.sim.cap()
    }

    fn elsewhere(&self, manager: u32) -> u32 {
        self.reach(Kind::Elsewhere, "elsewhere");
        self.sim.elsewhere(manager)
    }

    fn closed(&self, managers: &[u32]) -> Vec<u32> {
        self.reach(Kind::Other, "closed");
        self.sim.closed(managers)
    }

    fn look(&self, computer: Option<&str>, ask: &Ask<'_>) -> Facts {
        self.reach(Kind::Other, &format!("look at {}", computer.unwrap_or("this computer")));
        let mut facts = self.sim.look(computer, ask);
        if computer.is_none() && !ask.panes.is_empty() {
            facts.server = Some(100);
        }
        facts
    }

    fn send(&self, sending: &Sending) -> Sent {
        self.reach(Kind::Send, &format!("start on {}", sending.computer.as_deref().unwrap_or("this computer")));
        self.sim.send(sending)
    }

    fn tell(&self, manager: u32, run: Option<u64>, text: &str) -> Told {
        self.reach(Kind::Other, "tell");
        self.sim.tell(manager, run, text)
    }

    fn session_run(&self) -> Option<u64> {
        self.reach(Kind::Run, "session_run");
        Some(100)
    }
}

fn state(store: &Store, id: &str) -> State {
    store.read().unwrap().get(id).unwrap().state.clone()
}

/// This Computer is full, and `alpha` and `beta` take the work: `alpha` is the first in the file.
fn alpha_and_beta() -> Sim {
    let sim = Sim::new();
    sim.add("alpha", 2).add("beta", 2);
    sim.with(None, |host| {
        host.working = Some(1);
        host.limit = Some(1);
    });
    sim
}

/// The key of every start that was sent to the Computer.
fn sent_to(sim: &Sim, name: &str) -> Vec<String> {
    sim.of(Some(name), |host| host.sent.clone())
}

#[test]
fn work_that_no_computer_will_ever_take_is_refused_once_with_a_reason_for_each_and_is_the_same_when_asked_again() {
    let sim = Sim::new();
    sim.add("alpha", 2).add("beta", 0);
    sim.with(None, |host| host.agent.as_mut().unwrap().found = false);
    sim.with(Some("alpha"), |host| host.folders[0].seen = Found::Repo { first: FIRST.to_string(), head: "other".to_string(), dirty: false });
    let store = store(&sim, "none-accept");
    let (placed, new) = request(&store, &sim, ask("a")).unwrap();
    assert!(new);
    let State::Refused { why } = &placed.state else { panic!("{placed:?}") };
    for name in ["this computer", "alpha", "beta"] {
        assert!(why.contains(name), "a reason for {name}: {why}");
    }
    for seconds in [0, ACK_WAIT + 1, 3_600] {
        sim.tick(seconds);
        tick(&store, &sim).unwrap();
        let (again, new) = request(&store, &sim, ask("a")).unwrap();
        assert!(!new, "the same key is the same assignment");
        assert_eq!((again.id, again.state), (placed.id.clone(), placed.state.clone()));
    }
    assert_eq!(sim.began(), 0);
    for name in [None, Some("alpha"), Some("beta")] {
        assert!(sim.of(name, |host| host.sent.is_empty()), "{name:?} was sent nothing");
    }
}

#[test]
fn a_start_that_the_first_computer_refuses_is_the_one_answer_and_the_other_that_fits_is_not_asked() {
    let sim = alpha_and_beta();
    let said = "refused: pane 7 already started 6 agents";
    sim.with(Some("alpha"), |host| host.start = Start::Refuses(said.to_string()));
    let store = store(&sim, "refused-first");
    let placed = request(&store, &sim, ask("a")).unwrap().0;
    assert_eq!(placed.state, State::Refused { why: said.to_string() });
    // The refusal is about the Manager and not about the Computer: it is what every Computer would say, and what is sent is not moved to another. Asking again, and passes of the timer,
    // are told the same, and nothing is sent to either Computer once more.
    for seconds in [15, ACK_WAIT + 1, 3_600] {
        sim.tick(seconds);
        tick(&store, &sim).unwrap();
        let (again, new) = request(&store, &sim, ask("a")).unwrap();
        assert!(!new, "the same key is the same assignment");
        assert_eq!((again.id, again.state), (placed.id.clone(), placed.state.clone()));
    }
    assert_eq!(sent_to(&sim, "alpha"), vec![placed.id.clone()], "alpha was sent the start once");
    assert!(sent_to(&sim, "beta").is_empty(), "beta was never asked");
    assert_eq!(sim.began(), 0);
    let ledger = store.read().unwrap();
    assert_eq!((ledger.ours_on(Some("alpha"), None), ledger.ours_on(Some("beta"), None)), (0, 0), "nothing began, so no place is held");
}

#[test]
fn passes_that_come_while_a_start_is_made_find_it_in_progress_and_send_nothing_more() {
    let sim = alpha_and_beta();
    sim.with(Some("alpha"), |host| host.start = Start::Refuses("refused: pane 7 already started 6 agents".to_string()));
    let store = store(&sim, "during");
    let id = id_from(7, "a");
    let met = Mutex::new(None);
    let world = Cut::new(&sim);
    // While the start is on its way to alpha, the window's timer goes through the ledger, the Manager asks again with its key, a person looks at the assignment and tries to take it back.
    world.at(Moment::Send(1), |world| {
        let again = request(&store, world, ask("a")).unwrap();
        let shown = place(&store, world, &id, &mut Seen::default()).unwrap();
        let passed = tick(&store, world).unwrap();
        let taken_back = cancel(&store, &id).unwrap_err();
        *met.lock().unwrap() = Some((again, shown, passed, taken_back));
    });
    let (placed, new) = request(&store, &world, ask("a")).unwrap();
    assert!(new);
    let (again, shown, passed, taken_back) = met.lock().unwrap().take().expect("the other passes came");
    assert!(matches!(&again.0.state, State::Sent { computer: Some(name), .. } if name == "alpha") && !again.1, "{again:?}");
    assert!(matches!(&shown.state, State::Sent { computer: Some(name), .. } if name == "alpha"), "{shown:?}");
    assert!(passed.is_empty(), "the timer found nothing to place: {passed:?}");
    assert!(matches!(taken_back, Fault::Cannot { .. }), "{taken_back:?}");
    assert!(matches!(placed.state, State::Refused { .. }), "the pass that made the start is told what it came to: {placed:?}");
    assert_eq!(sent_to(&sim, "alpha"), vec![id.clone()]);
    assert!(sent_to(&sim, "beta").is_empty());
    assert_eq!(sim.began(), 0);
    assert_eq!(request(&store, &world, ask("a")).unwrap().0.state, placed.state, "asked again, it is that one answer");
}

#[test]
fn an_answer_that_comes_after_the_start_was_held_for_the_person_is_one_result_and_the_other_computer_is_not_asked() {
    let sim = alpha_and_beta();
    let store = store(&sim, "late");
    let id = id_from(7, "a");
    let world = Cut::new(&sim);
    // alpha makes the start and is a long while in answering: the timer finds a start that was written down as sent and was never answered, and holds it for the person.
    world.at(Moment::Send(1), |world| {
        sim.tick(ACK_WAIT + 5);
        tick(&store, world).unwrap();
    });
    let (placed, _) = request(&store, &world, ask("a")).unwrap();
    assert!(matches!(&placed.state, State::Unknown { computer: Some(name), .. } if name == "alpha"), "the answer that came late is dropped: {placed:?}");
    for seconds in [600, 3_600] {
        sim.tick(seconds);
        tick(&store, &sim).unwrap();
        let (again, new) = request(&store, &sim, ask("a")).unwrap();
        assert!(!new);
        assert_eq!(again.state, placed.state, "asked again it is the same result");
    }
    assert_eq!((sim.began(), sent_to(&sim, "alpha")), (1, vec![id.clone()]), "it began on alpha, once");
    assert!(sent_to(&sim, "beta").is_empty(), "and the other Computer was not asked to do it as well");
    // The person looks there and lets the assignment go: nothing is begun by that either.
    cancel(&store, &id).unwrap();
    assert!(matches!(state(&store, &id), State::Cancelled { .. }));
    assert_eq!(sim.began(), 1);
    assert!(sent_to(&sim, "beta").is_empty());
}

#[test]
fn a_refusal_that_comes_after_the_start_was_held_for_the_person_is_the_one_result_and_frees_the_place() {
    let sim = alpha_and_beta();
    let said = "refused: pane 7 already started 6 agents";
    sim.with(Some("alpha"), |host| host.start = Start::Refuses(said.to_string()));
    let store = store(&sim, "late-refusal");
    let id = id_from(7, "a");
    let held = Mutex::new(None);
    let world = Cut::new(&sim);
    // alpha says no and is a long while in saying it: the timer finds a start that was written down as sent and was never answered, and holds it for the person, with its place counted.
    world.at(Moment::Send(1), |world| {
        sim.tick(ACK_WAIT + 5);
        tick(&store, world).unwrap();
        *held.lock().unwrap() = Some((state(&store, &id), store.read().unwrap().ours_on(Some("alpha"), None)));
    });
    let (placed, _) = request(&store, &world, ask("a")).unwrap();
    let (while_held, place_while_held) = held.lock().unwrap().take().expect("the timer came while the start was made");
    assert!(matches!(&while_held, State::Unknown { computer: Some(name), .. } if name == "alpha"), "{while_held:?}");
    assert_eq!(place_while_held, 1, "while it is held it may be running, so it takes its place");
    // The refusal that came late is the one answer of the start, and says that nothing began: the pass that made the start is told it, and the place is free.
    assert_eq!(placed.state, State::Refused { why: said.to_string() });
    let ledger = store.read().unwrap();
    assert_eq!((ledger.ours_on(Some("alpha"), None), ledger.ours_on(Some("beta"), None)), (0, 0), "nothing began, so no place is held");
    // Asked again, and passes of the timer, are told the same. A refusal is final: it is not sent again, and the other Computer is not asked to do it instead.
    for seconds in [600, 3_600] {
        sim.tick(seconds);
        tick(&store, &sim).unwrap();
        let (again, new) = request(&store, &sim, ask("a")).unwrap();
        assert!(!new);
        assert_eq!(again.state, placed.state, "asked again it is the same result");
    }
    assert_eq!((sim.began(), sent_to(&sim, "alpha")), (0, vec![id.clone()]), "alpha was asked once, and nothing began");
    assert!(sent_to(&sim, "beta").is_empty(), "and the other Computer was not asked to do it instead");
}

#[test]
fn a_pass_whose_place_was_let_go_of_by_its_lease_leaves_the_place_that_another_pass_holds_on_the_other_computer() {
    let sim = alpha_and_beta();
    let store = store(&sim, "lease");
    // A pass holds a place on alpha, has looked at alpha a moment ago, and stops for longer than a place is held (the machine slept).
    let id = hold_a_place(&sim, &store, "a");
    assert!(matches!(state(&store, &id), State::Reserved { computer: Some(ref name), .. } if name == "alpha"));
    let allowed = sim.allowed();
    let at = sim.now.load(Ordering::SeqCst);
    let said = sim.look(Some("alpha"), &Ask { folders: &allowed[0].folders, agent: "claude", panes: &[] }).said_at(at);
    let looked = Looks { here: None, there: [("alpha".to_string(), said)].into_iter().collect() };
    sim.tick(LEASE + 1);
    sim.with(Some("alpha"), |host| host.up = false);
    // The window's timer goes through the ledger: the place on alpha is let go of, and the work is given a place on beta. Just before the timer looks again at that place, the first pass
    // comes back and looks again at the place that it believes it holds.
    let came_back = Mutex::new(None);
    let world = Cut::new(&sim);
    world.at(Moment::Elsewhere(2), |_| {
        let allowed = sim.allowed();
        let held = store.change(|ledger, now| Ok(ledger.recheck(&id, &Inputs { now, allowed: &allowed, looks: &looked, cap: 6, elsewhere: 0 }))).unwrap();
        *came_back.lock().unwrap() = Some(held);
    });
    let changed = tick(&store, &world).unwrap();
    let held = came_back.lock().unwrap().take().expect("the first pass came back");
    assert!(matches!(&held, Rechecked::NotReserved(State::Reserved { computer: Some(name), .. }) if name == "beta"), "it is the other pass's place, and is left as it is: {held:?}");
    assert_eq!(changed.len(), 1, "{changed:?}");
    assert!(matches!(state(&store, &id), State::Started { computer: Some(ref name), .. } if name == "beta"), "{:?}", state(&store, &id));
    assert_eq!((sim.began(), sent_to(&sim, "beta")), (1, vec![id.clone()]));
    assert!(sent_to(&sim, "alpha").is_empty());
}

#[test]
fn a_pass_that_comes_back_to_a_place_while_another_pass_makes_the_start_there_makes_none() {
    let sim = alpha_and_beta();
    let store = store(&sim, "mid-send");
    let id = id_from(7, "a");
    store.change(|ledger, now| ledger.request(ask("a"), Some(100), now, random_id)).unwrap();
    let wait = Duration::from_secs(30);
    let (parked, at_the_gate) = mpsc::channel();
    let (open, gate) = mpsc::channel();
    let (ended, ends) = mpsc::channel();
    let first = std::thread::scope(|scope| {
        // The first pass holds the place on alpha, looks at alpha again and finds that it fits, and is stopped before it writes the start down (the machine slept).
        let first = scope.spawn(|| {
            let world = Cut::new(&sim);
            world.at(Moment::Run(1), move |_| {
                parked.send(()).unwrap();
                gate.recv_timeout(wait).expect("the other pass let it go on");
            });
            let placed = place(&store, &world, &id, &mut Seen::default()).unwrap();
            ended.send(()).unwrap();
            placed
        });
        at_the_gate.recv_timeout(wait).expect("the first pass came to the gate");
        // More time has passed than a place is held for: the window's timer lets it go, gives the work a place again and makes the start. In the middle of that start the first pass goes on.
        sim.tick(LEASE + 1);
        let world = Cut::new(&sim);
        world.at(Moment::Send(1), move |_| {
            open.send(()).unwrap();
            ends.recv_timeout(wait).expect("the first pass ended");
        });
        tick(&store, &world).unwrap();
        first.join().unwrap()
    });
    assert!(matches!(&first.state, State::Sent { computer: Some(name), .. } if name == "alpha"), "the first pass found the start on its way: {first:?}");
    assert!(matches!(state(&store, &id), State::Started { computer: Some(ref name), .. } if name == "alpha"), "{:?}", state(&store, &id));
    assert_eq!((sim.began(), sent_to(&sim, "alpha")), (1, vec![id.clone()]), "one start was sent");
    assert!(sent_to(&sim, "beta").is_empty());
}

// Every pass of one request is cut in on, at each question that it asks of the world, by what another pass does, and the Computers and the clock change under it. After each question
// the ledger is compared with what the Computers did: one start at the most, a worker that began only where the ledger says so, an assignment that goes only forward, and the same assignment
// for the Manager that asks again with its key. The cases are made from a seed, so that a failure is told with the seed and the questions that led to it.

const KEY: &str = "the-one";

struct Rng(u64);

impl Rng {
    fn below(&mut self, n: u64) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        (z ^ (z >> 31)) % n
    }
}

/// What can happen to a Computer.
#[derive(Clone, Copy, Debug)]
enum Change {
    Down,
    Up,
    Full,
    Room,
    Behind,
    Level,
    Refuses,
    Works,
    Loses,
    Never,
    NoAgent,
}

const CHANGES: [Change; 11] =
    [Change::Down, Change::Up, Change::Full, Change::Room, Change::Behind, Change::Level, Change::Refuses, Change::Works, Change::Loses, Change::Never, Change::NoAgent];

/// What another pass, or the world, does at a moment of the pass that is going on.
#[derive(Clone, Copy, Debug)]
enum Act {
    Tick,
    Retry,
    Show,
    Cancel,
    Clock(u64),
    Host(usize, Change),
    TakeBack(usize),
}

/// This Computer, `alpha` and `beta`.
const NAMES: [Option<&str>; 3] = [None, Some("alpha"), Some("beta")];

fn apply(sim: &Sim, which: usize, change: Change) {
    let name = NAMES[which];
    sim.with(name, |host| match change {
        Change::Down => {
            host.up = false;
            host.why_down = "ssh: connect timed out".to_string();
        }
        Change::Up => host.up = true,
        Change::Full => {
            host.working = Some(2);
            host.limit = Some(2);
        }
        Change::Room => {
            host.working = Some(0);
            host.limit = Some(2);
        }
        Change::Behind => host.folders[0].seen = Found::Repo { first: FIRST.to_string(), head: "older".to_string(), dirty: false },
        Change::Level => host.folders[0].seen = Found::Repo { first: FIRST.to_string(), head: HEAD.to_string(), dirty: false },
        Change::Refuses => host.start = Start::Refuses(format!("refused: {} cannot start it", name.unwrap_or("this computer"))),
        Change::Works => host.start = Start::Works,
        Change::Loses => host.start = Start::LosesAnswer,
        Change::Never => host.start = Start::NeverArrives,
        Change::NoAgent => host.agent = Some(AgentFacts { found: false, account: None, spent: false, models: None }),
    });
}

fn random_act(rng: &mut Rng) -> Act {
    match rng.below(14) {
        0..=2 => Act::Tick,
        3..=4 => Act::Retry,
        5 => Act::Show,
        6 => Act::Cancel,
        7..=8 => Act::Clock([5, 15, 61, 125][rng.below(4) as usize]),
        9..=12 => Act::Host(rng.below(3) as usize, CHANGES[rng.below(CHANGES.len() as u64) as usize]),
        _ => Act::TakeBack(1 + rng.below(2) as usize),
    }
}

fn kind(state: &State) -> &'static str {
    match state {
        State::Waiting => "waiting",
        State::Reserved { .. } => "reserved",
        State::Sent { .. } => "sent",
        State::Started { .. } => "started",
        State::Over { .. } => "over",
        State::Refused { .. } => "refused",
        State::Cancelled { .. } => "cancelled",
        State::Unknown { .. } => "unknown",
    }
}

/// Whether an assignment may be seen to go from `from` to `to`: forward, a place that is let go of waits again, and an end stays what it is (but for a worker that is over, a held start that the
/// person lets go of, and a start that was held for want of an answer and is then answered with a refusal: nothing began, so it ends as refused).
fn may_go(from: &State, to: &State) -> bool {
    let rank = |state: &State| match state {
        State::Waiting => 0,
        State::Reserved { .. } => 1,
        State::Sent { .. } => 2,
        State::Started { .. } | State::Refused { .. } | State::Cancelled { .. } | State::Unknown { .. } => 3,
        State::Over { .. } => 4,
    };
    kind(from) == kind(to)
        || matches!((from, to), (State::Reserved { .. }, State::Waiting) | (State::Started { .. }, State::Over { .. }) | (State::Unknown { .. }, State::Cancelled { .. } | State::Refused { .. }))
        || (rank(from) < 3 && rank(to) >= rank(from))
}

/// One case, and what is found wrong in it. A look is made on a thread of its own and a panic there is dropped by the placement, so what is found wrong is kept and raised by the test.
struct Run<'a> {
    sim: &'a Sim,
    store: &'a Store,
    id: String,
    seed: u64,
    gate: Mutex<()>,
    trail: Mutex<Vec<String>>,
    last: Mutex<Option<State>>,
    broke: Mutex<Option<String>>,
}

impl Run<'_> {
    fn note(&self, line: String) {
        self.trail.lock().unwrap().push(line);
    }

    fn fail(&self, why: &str) {
        let trail = self.trail.lock().unwrap();
        let from = trail.len().saturating_sub(90);
        let mut broke = self.broke.lock().unwrap();
        if broke.is_none() {
            *broke = Some(format!("seed {}: {why}\n{}", self.seed, trail[from..].join("\n")));
        }
    }

    fn verdict(&self) {
        if let Some(broke) = self.broke.lock().unwrap().as_ref() {
            panic!("{broke}");
        }
    }

    /// Compares the ledger with the Computers at this moment. The looks of the threads of a pass are made one at a time, so that what is seen last was seen later; and what the Computers did is
    /// read before what the ledger says (a start is written down as sent before it is made, and it is made before a worker begins), so that a pass that goes on while this one reads cannot
    /// make the ledger seem behind.
    fn observe(&self, label: &str) {
        self.note(label.to_string());
        let _turn = self.gate.lock().unwrap();
        let began = self.sim.began();
        let sent: usize = NAMES.into_iter().map(|name| self.sim.of(name, |host| host.sent.len())).sum();
        let Ok(ledger) = self.store.read() else { return };
        let Some(item) = ledger.get(&self.id) else { return };
        let state = item.state.clone();
        let regress = {
            let mut last = self.last.lock().unwrap();
            let bad = last.as_ref().filter(|before| !may_go(before, &state)).cloned();
            *last = Some(state.clone());
            bad
        };
        let said = |why: &str| self.fail(&format!("{label}: {why}: state {state:?}, {sent} start(s) sent, {began} worker(s) began"));
        if let Some(before) = regress {
            return said(&format!("the state went from {before:?} to {state:?}"));
        }
        if sent > 1 {
            return said("more than one start was sent");
        }
        if began > 1 || (began == 1 && sent == 0) {
            return said("a worker began that was not asked for once");
        }
        if sent == 1 && matches!(state, State::Waiting | State::Reserved { .. }) {
            return said("a start was sent and the ledger says it was not");
        }
        match &state {
            State::Started { computer, pane, .. } | State::Over { computer, pane, .. } => {
                if !self.sim.of(computer.as_deref(), |host| host.began.iter().any(|(key, number, ..)| *key == self.id && number == pane)) {
                    return said("it says it began where nothing began");
                }
            }
            State::Refused { .. } if began > 0 => return said("it says it was refused and a worker began"),
            _ => {}
        }
    }

    fn act(&self, world: &Cut<'_>, act: Act) {
        match act {
            Act::Tick => {
                let _ = tick(self.store, world);
            }
            Act::Retry => {
                let _ = request(self.store, world, ask(KEY));
            }
            Act::Show => {
                let _ = place(self.store, world, &self.id, &mut Seen::default());
            }
            Act::Cancel => {
                let _ = cancel(self.store, &self.id);
            }
            Act::Clock(seconds) => self.sim.tick(seconds),
            Act::Host(which, change) => apply(self.sim, which, change),
            Act::TakeBack(which) => {
                if let Some(name) = NAMES[which] {
                    self.sim.take_back(name);
                }
            }
        }
    }
}

fn one_case(seed: u64) {
    let mut rng = Rng(seed.wrapping_mul(0x2545_F491_4F6C_DD1D).wrapping_add(1));
    let sim = Sim::new();
    sim.add("alpha", 1 + rng.below(2) as u32).add("beta", 1 + rng.below(2) as u32);
    for which in 0..3 {
        for _ in 0..rng.below(3) {
            if rng.below(3) == 0 {
                apply(&sim, which, CHANGES[rng.below(CHANGES.len() as u64) as usize]);
            }
        }
    }
    if seed % 3 == 0 {
        // This Computer is full, so that the two others are the ones to choose from.
        apply(&sim, 0, Change::Full);
    }
    if seed % 4 == 0 {
        apply(&sim, 1, Change::Refuses);
        apply(&sim, 2, Change::Refuses);
    }
    let store = store(&sim, &format!("cut-in-{seed}"));
    let run = Run { sim: &sim, store: &store, id: id_from(7, KEY), seed, gate: Mutex::new(()), trail: Mutex::new(Vec::new()), last: Mutex::new(None), broke: Mutex::new(None) };
    let mut world = Cut::new(&sim);
    world.watch = Some(Box::new(|what| run.observe(what)));
    for _ in 0..rng.below(4) {
        let (call, act) = (1 + rng.below(50) as u32, random_act(&mut rng));
        let run = &run;
        world.at(Moment::Call(call), move |world| {
            run.note(format!("another pass or the world does {act:?}"));
            run.act(world, act);
        });
    }
    let first = request(&store, &world, ask(KEY));
    run.observe(&format!("after the first request: {:?}", first.as_ref().map(|(placed, _)| kind(&placed.state))));
    run.verdict();
    for _ in 0..rng.below(6) {
        let act = random_act(&mut rng);
        run.observe(&format!("then {act:?}"));
        run.act(&world, act);
        // The Manager asks again with its key: it is told the one assignment it made, whatever happened since.
        if let Ok((again, new)) = request(&store, &world, ask(KEY))
            && (again.id != run.id || new)
        {
            run.fail(&format!("a retry with the key was given another assignment: {again:?}, new {new}"));
        }
        run.verdict();
    }
    // Everything runs its course: the clock goes on, the passes go on, and nothing is left in flight.
    for step in [LEASE + 1, LEASE + 1, ACK_WAIT + 1, 600] {
        sim.tick(step);
        let _ = tick(&store, &world);
        run.verdict();
    }
    if let Some(item) = store.read().unwrap().get(&run.id)
        && matches!(item.state, State::Reserved { .. } | State::Sent { .. })
    {
        run.fail(&format!("left in flight after the clock went on: {:?}", item.state));
    }
    run.verdict();
}

#[test]
fn a_request_that_other_passes_cut_in_on_at_every_question_is_started_once_at_the_most_and_ends_as_the_computers_did() {
    for seed in 0..150 {
        one_case(seed);
    }
}
