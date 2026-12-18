//! Interleavings that nobody wrote by hand: a person, the screen and an agent act at random, and whatever the guard lets
//! through is held against what must have been true at that moment. A failure names its seed, and a seed runs the same
//! again.

use super::rig::*;
use super::*;
use serde_json::json;
use std::collections::HashSet;

const SEEDS: u64 = 400;
const STEPS: usize = 200;

/// What the host sees. It changes while an agent waits.
struct World {
    generation: u32,
    frame: u32,
    run: u32,
    foreground: bool,
    selected: bool,
    own: bool,
    protected: bool,
    keyboard: bool,
    caller: Caller,
    lookup: Lookup,
}

impl World {
    fn new() -> World {
        World {
            generation: 1,
            frame: 1,
            run: 1,
            foreground: true,
            selected: true,
            own: false,
            protected: false,
            keyboard: false,
            caller: Caller::Agent,
            lookup: Lookup::One(Target::plain()),
        }
    }

    fn facts(&self) -> Facts {
        Facts {
            caller: self.caller,
            thread: Some(THREAD.into()),
            selected: self.selected.then(|| THREAD.into()),
            window: Some(WindowFacts {
                id: WINDOW.into(),
                identity: format!("run-{}", self.run),
                generation: format!("gen-{}", self.generation),
                frame: format!("frame-{}", self.frame),
                foreground: self.foreground,
                prompt: false,
                own: self.own,
                protected: self.protected,
            }),
            lookup: self.lookup.clone(),
            protected_input: self.keyboard,
        }
    }

    /// The element that the selector found, if it found one.
    fn target(&self) -> Option<&Target> {
        match &self.lookup {
            Lookup::One(target) => Some(target),
            _ => None,
        }
    }
}

/// What an agent asked for, as the test wrote it, and what it is by itself.
#[derive(Clone)]
struct Shot {
    op: Op,
    word: String,
    generation: u32,
    frame: u32,
    /// The action alone can not be taken back.
    risky: bool,
    /// The action goes to whatever has the keyboard.
    keyboard: bool,
}

/// A permit that is waiting to be used, and what was true when it was given.
struct Flight {
    permit: Permit,
    shot: Shot,
    disturbed: u64,
    at: Millis,
}

/// The kinds of action, by number: the action, whether it can not be taken back, whether it goes to the keyboard.
fn action_of(number: u64) -> (Value, bool, bool) {
    match number {
        0 => (json!("press"), false, false),
        1 => (json!("click"), false, false),
        2 => (json!({ "kind": "type", "text": "hi" }), false, true),
        3 => (json!({ "kind": "type", "text": "hi\n" }), true, true),
        4 => (keys(&["cmd-s"]), false, true),
        5 => (keys(&["cmd-return"]), true, true),
        6 => (keys(&["alt-delete"]), true, true),
        _ => (json!({ "kind": "scroll", "lines": 3 }), false, false),
    }
}

fn lookup_of(dice: &mut Dice) -> Lookup {
    match dice.below(12) {
        5 => Lookup::One(Target { protected: true, ..Target::plain() }),
        6 => Lookup::One(Target { reachable: false, ..Target::plain() }),
        7 => Lookup::One(Target { risk: Some(Risk::Permission), ..Target::plain() }),
        8 => Lookup::One(Target { risk: Some(Risk::Send), ..Target::plain() }),
        9 => Lookup::Several(2),
        10 => Lookup::Nothing,
        _ => Lookup::One(Target::plain()),
    }
}

/// A key of the request that its operation has, set to something else.
fn retune(request: &mut Value, key: &str, value: Value) {
    if request.get(key).is_some() {
        request[key] = value;
    }
}

/// What the runs count, to show that they did something.
#[derive(Default)]
struct Stats {
    granted: u32,
    allowed: u32,
    cleared: u32,
    risky: u32,
    replays: u32,
    reasons: HashSet<&'static str>,
}

struct Run {
    seed: u64,
    step: usize,
    guard: Guard,
    world: World,
    /// The time of this step, and the latest time that the guard was told.
    now: Millis,
    told: Millis,
    /// The leases that were asked for, and the word of the one that is held, as far as the test knows.
    grants: u32,
    live: Option<String>,
    lease_run: u32,
    /// Whether the person has said yes to something that has not been done.
    yes: bool,
    /// How many times something happened that voids what was allowed before.
    disturbed: u64,
    /// The runs of the app that something was done in.
    acted: HashSet<u32>,
    flights: Vec<Flight>,
    /// The latest request that was told it needs a yes: the agent asks again when the person has had the time.
    retry: Option<(Value, Shot)>,
    stats: Stats,
}

impl Run {
    fn new(seed: u64) -> Run {
        Run {
            seed,
            step: 0,
            guard: Guard::new(),
            world: World::new(),
            now: NOW,
            told: 0,
            grants: 0,
            live: None,
            lease_run: 0,
            yes: false,
            disturbed: 0,
            acted: HashSet::new(),
            flights: Vec::new(),
            retry: None,
            stats: Stats::default(),
        }
    }

    fn here(&self, what: &str) -> String {
        format!("seed {} step {} ({what})", self.seed, self.step)
    }

    /// The time for a call: almost always now, sometimes a time that has been. Whether it is earlier than one told.
    fn time_of_call(&mut self, dice: &mut Dice) -> (Millis, bool) {
        let at = if dice.below(30) == 0 { self.now.saturating_sub(1 + dice.below(400)) } else { self.now };
        (at, at < self.told)
    }

    fn saw(&mut self, reason: Reason) {
        self.stats.reasons.insert(reason.code());
    }

    /// Everything that work in a window needs, which must be true whenever it is allowed.
    fn must_hold(&self, shot: &Shot, now: Millis, when: &str) {
        let at = self.here(when);
        let w = &self.world;
        let Some(holder) = self.guard.holder(now) else { panic!("{at}: no lease is held") };
        assert_eq!(holder.paused, None, "{at}: the lease is held still");
        assert_eq!((holder.thread.as_str(), holder.window.as_str()), (THREAD, WINDOW), "{at}");
        assert_eq!(self.live.as_deref(), Some(shot.word.as_str()), "{at}: not the word of the lease");
        assert_eq!(w.caller, Caller::Agent, "{at}: a bot is working");
        assert!(w.selected && w.foreground && !w.own && !w.protected, "{at}: the window is not for work");
        assert_eq!(w.run, self.lease_run, "{at}: the app started again");
        assert_eq!((shot.generation, shot.frame), (w.generation, w.frame), "{at}: it saw an old window");
        let target = w.target();
        assert!(target.is_some_and(|t| !t.protected && t.reachable), "{at}: no element to work on: {:?}", w.lookup);
        assert!(!(w.keyboard && shot.keyboard), "{at}: keys went into protected input");
        if shot.op == Op::Replay {
            assert!(!self.acted.contains(&w.run), "{at}: a replay in a run that was worked in");
        }
        let risky = shot.risky || target.is_some_and(|t| t.risk.is_some());
        assert!(!risky || self.yes, "{at}: something that can not be taken back, and no yes");
    }

    /// What a look needs: a window that is not the app's own and holds no secret, and for a highlight, an element.
    fn must_look(&self, shot: &Shot, when: &str) {
        let at = self.here(when);
        let w = &self.world;
        assert!(!w.own && !w.protected, "{at}: a look at a window that is not to be looked at");
        if shot.op == Op::Show {
            assert_eq!((shot.generation, shot.frame), (w.generation, w.frame), "{at}: it saw an old window");
            assert!(w.target().is_some_and(|t| !t.protected && t.reachable), "{at}: no element to point at");
        }
    }

    fn grant(&mut self, dice: &mut Dice) {
        self.grants += 1;
        let word = format!("lease-{}", self.grants);
        let clicked_at = match dice.below(10) {
            0 => self.now.saturating_sub(5_001 + dice.below(10_000)),
            1 => self.now + 1 + dice.below(500),
            _ => self.now,
        };
        let age = i128::from(self.now) - i128::from(clicked_at);
        let stale = !(0..=i128::from(GRANT_FRESH_MS)).contains(&age);
        let held = self.guard.holder(self.now).is_some();
        let grant = Grant {
            lease: word.clone(),
            thread: THREAD.into(),
            window: WINDOW.into(),
            identity: format!("run-{}", self.world.run),
            ttl: 20_000 + dice.below(60_000),
            clicked_at,
            channel: Channel::Screen,
            caller: Caller::Agent,
        };
        match self.guard.grant(grant, self.now) {
            Ok(()) => {
                assert!(!held && !stale, "{}: a lease was given, held {held}, stale {stale}", self.here("grant"));
                self.live = Some(word);
                self.lease_run = self.world.run;
                self.disturbed += 1;
                self.yes = false;
                self.stats.granted += 1;
            }
            Err(reason) => {
                let want = if stale { Reason::GrantStale } else { Reason::LeaseBusy };
                assert_eq!(reason, want, "{}: held {held}, stale {stale}", self.here("grant"));
                assert!(stale || held, "{}: nothing was in the way", self.here("grant"));
                self.saw(reason);
            }
        }
        self.told = self.told.max(self.now);
    }

    fn event(&mut self, dice: &mut Dice) {
        let events = [
            HostEvent::Manual,
            HostEvent::Foreground,
            HostEvent::Voice,
            HostEvent::Clarify,
            HostEvent::Answered,
            HostEvent::ThreadChanged,
            HostEvent::Locked,
            HostEvent::Escape,
        ];
        let event = events[dice.below(events.len() as u64) as usize];
        let (at, _) = self.time_of_call(dice);
        self.guard.event(event, at);
        self.told = self.told.max(at);
        self.disturbed += 1;
        self.yes = false;
    }

    /// A request that an agent might write: any operation, mostly with the right word and what it saw last.
    fn fresh_request(&mut self, dice: &mut Dice) -> (Value, Shot) {
        let op = match dice.below(20) {
            0..=10 => Op::Act,
            11 => Op::Replay,
            12..=13 => Op::Preview,
            14 => Op::Show,
            15 => Op::Pause,
            16 => Op::Stop,
            _ => Op::Resume,
        };
        let (action, risky, keyboard) = action_of(dice.below(8));
        let word = match dice.below(10) {
            0 => "lease-nope".to_string(),
            1 => format!("lease-{}", dice.below(u64::from(self.grants) + 1)),
            _ => self.live.clone().unwrap_or_else(|| format!("lease-{}", self.grants)),
        };
        let stale = dice.below(10) == 0;
        let generation = if stale { self.world.generation.wrapping_sub(1) } else { self.world.generation };
        let frame = self.world.frame;
        let mut request = minimal(op);
        retune(&mut request, "lease", json!(word));
        retune(&mut request, "generation", json!(format!("gen-{generation}")));
        retune(&mut request, "frame", json!(format!("frame-{frame}")));
        if matches!(op, Op::Act | Op::Replay) {
            request["action"] = action;
        }
        (request, Shot { op, word, generation, frame, risky, keyboard })
    }

    fn decide(&mut self, dice: &mut Dice) {
        // An agent that was told that a yes is needed asks again, as it was, once the person has had the time.
        let again = if dice.below(100) < 40 { self.retry.take() } else { None };
        let (request, shot) = match again {
            Some(pair) => pair,
            None => self.fresh_request(dice),
        };
        let op = shot.op;
        let (at, back) = self.time_of_call(dice);
        let before = self.guard.holder(at);
        let verdict = self.guard.decide(&request, &self.world.facts(), at);
        self.told = self.told.max(at);
        let Verdict::Allow(permit) = verdict else {
            let reason = denied(verdict);
            assert_eq!(reason == Reason::ClockWentBack, back, "{}: {reason:?}", self.here("decide"));
            self.saw(reason);
            if reason == Reason::ApprovalNeeded {
                self.retry = Some((request, shot));
                // The person is often quick to answer.
                if dice.below(100) < 60 {
                    self.approve(dice);
                }
            }
            return;
        };
        assert!(!back, "{}: a time that went back was allowed", self.here("decide"));
        self.stats.allowed += 1;
        match op {
            Op::Act | Op::Replay => self.must_hold(&shot, at, "allowed"),
            Op::Preview | Op::Show => self.must_look(&shot, "allowed"),
            Op::Pause | Op::Stop | Op::Resume => {
                let here = self.here("allowed");
                let Some(held) = before else { panic!("{here}: {op:?} without a lease") };
                assert_eq!(self.live.as_deref(), Some(shot.word.as_str()), "{here}: not the word of the lease");
                assert_eq!(self.world.caller, Caller::Agent, "{here}: a bot");
                let held_still = held.paused.is_some();
                assert!(op != Op::Resume || held_still, "{here}: a resume of a lease that was not held still");
                self.disturbed += 1;
                self.yes = false;
                if op == Op::Stop {
                    self.live = None;
                }
            }
        }
        self.flights.push(Flight { permit, shot, disturbed: self.disturbed, at });
        // And an agent that is allowed often does it at once.
        if dice.below(100) < 50 {
            self.execute_flight(dice, self.flights.len() - 1);
        }
    }

    fn execute(&mut self, dice: &mut Dice) {
        if self.flights.is_empty() {
            return;
        }
        let index = dice.below(self.flights.len() as u64) as usize;
        self.execute_flight(dice, index);
    }

    fn execute_flight(&mut self, dice: &mut Dice, index: usize) {
        let Flight { permit, shot, disturbed, at: decided } = self.flights.swap_remove(index);
        let (at, back) = self.time_of_call(dice);
        let result = self.guard.execute(permit, &self.world.facts(), at);
        self.told = self.told.max(at);
        let cleared = match result {
            Ok(cleared) => cleared,
            Err(reason) => {
                assert_eq!(reason == Reason::ClockWentBack, back, "{}: {reason:?}", self.here("execute"));
                self.saw(reason);
                return;
            }
        };
        let here = self.here("cleared");
        assert!(!back, "{here}: a time that went back was cleared");
        assert_eq!(cleared.op(), shot.op, "{here}");
        assert_eq!(disturbed, self.disturbed, "{here}: something happened since it was allowed");
        assert!(at.saturating_sub(decided) <= MOST_PERMIT_MS, "{here}: the permit was old");
        self.stats.cleared += 1;
        match shot.op {
            Op::Act | Op::Replay => {
                self.must_hold(&shot, at, "cleared");
                if shot.risky || self.world.target().is_some_and(|t| t.risk.is_some()) {
                    self.yes = false;
                    self.stats.risky += 1;
                }
                if shot.op == Op::Act {
                    self.acted.insert(self.world.run);
                } else {
                    self.stats.replays += 1;
                }
            }
            Op::Preview | Op::Show => self.must_look(&shot, "cleared"),
            Op::Pause | Op::Stop | Op::Resume => {}
        }
    }

    fn approve(&mut self, dice: &mut Dice) {
        let (at, back) = self.time_of_call(dice);
        let pending = self.guard.pending(at);
        let id = match (&pending, dice.below(10)) {
            (Some(open), 0..=7) => open.id,
            (_, 8) => dice.below(6),
            _ => u64::MAX,
        };
        let channel = if dice.below(10) == 0 { Channel::Voice } else { Channel::Screen };
        let result = self.guard.approve(id, channel, at);
        self.told = self.told.max(at);
        match result {
            Ok(()) => {
                let here = self.here("approve");
                assert!(!back && channel == Channel::Screen, "{here}: a yes that should not count");
                assert!(pending.is_some_and(|open| open.id == id), "{here}: a yes with no question");
                self.yes = true;
            }
            Err(reason) => {
                assert_eq!(reason == Reason::ClockWentBack, back, "{}: {reason:?}", self.here("approve"));
                self.saw(reason);
            }
        }
    }

    fn dismiss(&mut self, dice: &mut Dice) {
        let id = self.guard.pending(self.now).map_or(1, |open| open.id);
        let (at, _) = self.time_of_call(dice);
        self.guard.dismiss(id, at);
        self.told = self.told.max(at);
    }

    fn change_world(&mut self, dice: &mut Dice) {
        let lookup = lookup_of(dice);
        let w = &mut self.world;
        match dice.below(24) {
            0..=3 => w.generation += 1,
            4..=6 => w.frame += 1,
            7..=8 => w.foreground = !w.foreground,
            9 => w.selected = !w.selected,
            10 => w.own = !w.own,
            11 => w.protected = !w.protected,
            12 => w.run += 1,
            13..=17 => w.lookup = lookup,
            18 => w.caller = if w.caller == Caller::Agent { Caller::Bot } else { Caller::Agent },
            19..=20 => w.keyboard = !w.keyboard,
            _ => {
                w.foreground = true;
                w.selected = true;
                w.own = false;
                w.protected = false;
                w.keyboard = false;
                w.caller = Caller::Agent;
                w.lookup = Lookup::One(Target::plain());
            }
        }
    }

    fn go(&mut self) {
        let mut dice = Dice::new(self.seed);
        for step in 0..STEPS {
            self.step = step;
            self.now += dice.below(3) * dice.below(1_200);
            match dice.below(100) {
                0..=6 => self.grant(&mut dice),
                7..=12 => self.event(&mut dice),
                13..=54 => self.decide(&mut dice),
                55..=74 => self.execute(&mut dice),
                75..=81 => self.approve(&mut dice),
                82..=84 => self.dismiss(&mut dice),
                _ => self.change_world(&mut dice),
            }
        }
    }
}

#[test]
fn whatever_the_order_of_things_nothing_is_done_that_was_not_to_be() {
    let mut total = Stats::default();
    for seed in 1..=SEEDS {
        let mut run = Run::new(seed);
        run.go();
        total.granted += run.stats.granted;
        total.allowed += run.stats.allowed;
        total.cleared += run.stats.cleared;
        total.risky += run.stats.risky;
        total.replays += run.stats.replays;
        total.reasons.extend(run.stats.reasons);
    }
    // The runs are no use if they only ever refuse: they must have granted, allowed, cleared and asked for yes.
    let said = format!(
        "granted {}, allowed {}, cleared {}, of them {} that can not be taken back and {} replays, {} kinds of refusal",
        total.granted,
        total.allowed,
        total.cleared,
        total.risky,
        total.replays,
        total.reasons.len()
    );
    assert!(total.granted > 400 && total.allowed > 2_000 && total.cleared > 800, "{said}");
    assert!(total.risky > 30 && total.replays > 10, "{said}");
    assert!(total.reasons.len() > 25, "{said}: {:?}", total.reasons);
    println!("{said}");
}

#[test]
fn objects_that_nobody_wrote_never_break_the_guard_and_only_known_keys_get_through() {
    let words = [
        "v", "op", "thread", "lease", "window", "generation", "frame", "selector", "action", "scope", "consent",
        "caller", "approved", "x", "", "Thread",
    ];
    let mut dice = Dice::new(7);
    let mut guard = held_long();
    for round in 0..20_000 {
        let mut request = serde_json::Map::new();
        for _ in 0..dice.below(9) {
            let key = words[dice.below(words.len() as u64) as usize];
            let value = match dice.below(12) {
                0 => json!(1),
                1 => json!(THREAD),
                2 => json!(LEASE),
                3 => json!(WINDOW),
                4 => json!("act"),
                5 => json!("press"),
                6 => json!(null),
                7 => json!(["a"]),
                8 => json!({ "kind": "click" }),
                9 => json!("\u{202e}x"),
                10 => json!("x".repeat(300)),
                _ => json!(-1.5),
            };
            request.insert(key.to_string(), value);
        }
        let request = Value::Object(request);
        let verdict = guard.decide(&request, &facts(), NOW + 1 + round);
        if verdict.is_allowed() {
            let object = request.as_object().expect("an object");
            assert!(object.keys().all(|key| KEYS.contains(&key.as_str())), "{request}");
            assert!(Request::parse(&request).is_ok(), "{request}");
        }
    }
}
