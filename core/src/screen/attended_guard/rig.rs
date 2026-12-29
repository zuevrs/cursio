//! What the tests of the guard share: a host that knows one Thread, and the smallest complete request of each operation.

use super::*;
use serde_json::{Value, json};

pub(super) const NOW: Millis = 10_000;
pub(super) const THREAD: &str = "thread-a";
pub(super) const OTHER: &str = "thread-b";
pub(super) const LEASE: &str = "lease-1";
pub(super) const WINDOW: &str = "window-1";
pub(super) const IDENTITY: &str = "run-1";
pub(super) const GENERATION: &str = "gen-1";
pub(super) const FRAME: &str = "frame-1";
/// How long the lease of `grant` lasts.
pub(super) const TTL: Millis = 60_000;

/// The window of the lease as the host sees it: in front, and as the requests of `minimal` saw it.
pub(super) fn seen() -> WindowFacts {
    WindowFacts {
        id: WINDOW.into(),
        identity: IDENTITY.into(),
        generation: GENERATION.into(),
        frame: FRAME.into(),
        foreground: true,
        prompt: false,
        own: false,
        protected: false,
    }
}

/// A host that knows who is asking, the agent of a Thread that the person has open, sees the window, and finds one
/// plain element where the selector points.
pub(super) fn facts_of(thread: &str) -> Facts {
    Facts {
        caller: Caller::Agent,
        thread: Some(thread.into()),
        selected: Some(thread.into()),
        window: Some(seen()),
        lookup: Lookup::One(Target::plain()),
        protected_input: false,
    }
}

/// The host of the Thread that holds the lease, with `target` found where the selector points.
pub(super) fn found(target: Target) -> Facts {
    Facts { lookup: Lookup::One(target), ..facts() }
}

/// The host of the Thread that holds the lease, with one element found that may carry a risk.
pub(super) fn finding(risk: Option<Risk>) -> Facts {
    found(Target { risk, ..Target::plain() })
}

/// The host of the Thread that holds the lease.
pub(super) fn facts() -> Facts {
    facts_of(THREAD)
}

/// What the host gives when a person has said yes on the screen to the agent of the Thread, for the window.
pub(super) fn grant() -> Grant {
    Grant {
        lease: LEASE.into(),
        thread: THREAD.into(),
        window: WINDOW.into(),
        identity: IDENTITY.into(),
        ttl: TTL,
        clicked_at: NOW,
        channel: Channel::Screen,
        caller: Caller::Agent,
    }
}

impl Guard {
    /// Takes a grant at `at` for a yes that the person said at that very moment, as a host does.
    pub(super) fn give(&mut self, grant: Grant, at: Millis) -> Result<(), Reason> {
        self.grant(Grant { clicked_at: at, ..grant }, at)
    }
}

/// A guard that holds the lease of `grant` for as long as a lease can last, given at `NOW`.
pub(super) fn held_long() -> Guard {
    let mut guard = Guard::new();
    guard.give(Grant { ttl: MOST_LEASE_MS, ..grant() }, NOW).expect("the lease is given");
    guard
}

/// A guard that holds the lease of `grant`, given at `NOW`.
pub(super) fn held() -> Guard {
    let mut guard = Guard::new();
    guard.give(grant(), NOW).expect("the lease is given");
    guard
}

/// When something happens to the lease of `held`: a second after it was given.
pub(super) const AT: Millis = NOW + 1_000;

/// A guard whose lease was held still by an event at `AT`.
pub(super) fn held_still_by(event: HostEvent) -> Guard {
    let mut guard = held();
    guard.event(event, AT);
    guard
}

/// The permit of an operation that the guard allows at `at`, for the Thread that holds the lease.
pub(super) fn allowed(guard: &mut Guard, op: Op, at: Millis) -> Permit {
    match guard.decide(&minimal(op), &facts(), at) {
        Verdict::Allow(permit) => permit,
        other => panic!("{} was expected to be allowed, and this is {other:?}", op.word()),
    }
}

/// The smallest request that is complete for an operation, from the Thread that holds the lease.
pub(super) fn minimal(op: Op) -> Value {
    let mut request = json!({ "v": 1, "op": op.word(), "thread": THREAD });
    let more = match op {
        Op::Preview => json!({ "window": WINDOW }),
        Op::Show => json!({ "window": WINDOW, "generation": GENERATION, "frame": FRAME, "selector": "ref-3" }),
        Op::Act | Op::Replay => json!({
            "lease": LEASE, "window": WINDOW, "generation": GENERATION, "frame": FRAME, "selector": "ref-3",
            "action": "press"
        }),
        Op::Pause | Op::Stop => json!({ "lease": LEASE }),
        Op::Resume => json!({ "lease": LEASE, "window": WINDOW, "generation": GENERATION, "frame": FRAME }),
    };
    for (key, value) in more.as_object().expect("an object") {
        request[key.as_str()] = value.clone();
    }
    request
}

/// The request of an operation with an action in it.
pub(super) fn doing(op: Op, action: Value) -> Value {
    with(minimal(op), "action", action)
}

/// The action that presses keys.
pub(super) fn keys(keys: &[&str]) -> Value {
    json!({ "kind": "key", "keys": keys })
}

/// A request that sends: a return with a modifier, which sends where a field sends on return.
pub(super) fn sends() -> Value {
    doing(Op::Act, keys(&["cmd-return"]))
}

/// A guard that holds a lease for as long as one can last and has been asked to allow `request` at `at`, and the
/// question that is open.
pub(super) fn asked(request: &Value, at: Millis) -> (Guard, Pending) {
    let mut guard = held_long();
    assert_eq!(denied(guard.decide(request, &facts(), at)), Reason::ApprovalNeeded);
    let pending = guard.pending(at).expect("a question is open");
    (guard, pending)
}

/// A guard where the person has said yes to `request`, and the time after the yes.
pub(super) fn approved(request: &Value, at: Millis) -> (Guard, Millis) {
    let (mut guard, pending) = asked(request, at);
    guard.approve(pending.id, Channel::Screen, at + 1).expect("the person says yes");
    (guard, at + 2)
}

/// The request with a key set, or added.
pub(super) fn with(mut request: Value, key: &str, value: Value) -> Value {
    request[key] = value;
    request
}

/// The request with a key taken out.
pub(super) fn without(mut request: Value, key: &str) -> Value {
    request.as_object_mut().expect("an object").remove(key);
    request
}

/// The host of the Thread that holds the lease, with the window changed by `change`.
pub(super) fn host_with(change: impl FnOnce(&mut WindowFacts)) -> Facts {
    let mut window = seen();
    change(&mut window);
    Facts { window: Some(window), ..facts() }
}

/// The reason of a refusal; anything else fails the test.
pub(super) fn denied(verdict: Verdict) -> Reason {
    match verdict {
        Verdict::Deny(reason) => reason,
        other => panic!("a refusal was expected, and this is {other:?}"),
    }
}

/// The reason that `execute` refused for; anything else fails the test.
pub(super) fn denied_of(result: Result<Cleared, Reason>) -> Reason {
    match result {
        Err(reason) => reason,
        Ok(cleared) => panic!("a refusal was expected, and this is {cleared:?}"),
    }
}

/// Numbers that are the same on every run, for a seed (xorshift).
pub(super) struct Dice(u64);

impl Dice {
    pub(super) fn new(seed: u64) -> Dice {
        Dice(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }

    /// A number below `most`.
    pub(super) fn below(&mut self, most: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % most
    }
}
