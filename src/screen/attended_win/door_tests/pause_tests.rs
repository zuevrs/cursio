//! A person's hand, put into the work of the Windows door at each instant where it can land, and the old yes that the door must not honour after it.
//!
//! The way a hand goes. The host's controller hears it (`Signal::ManualInput`), or the person presses Pause, or the agent holds itself back; the controller holds the lease back and tells the platform
//! with a `pause`, the relay carries that to the door, the door holds what it has armed and asks the adapter to hold its lease and put out what it showed. These tests follow that way over the fake
//! Windows, with no thread and no clock (`seams`): the hand lands at each instant of a look, a pointing, a press, a go on and a yes, and each time the same must hold.
//! - Safe: nothing is shown or done after the hand that the person did not let through again, and what the world saw done is what the adapter said it did.
//! - Alive: the person can always take the lease back and make a new one, and can always go on (once, or twice where the pause was on its way when the lease was made or the go on was said), and the
//!   agent then looks again and works.
//!
//! What this does not hold: that anything on Windows tells the controller of a hand. `attended_win` is test-only and nothing in the app watches the mouse or the keyboard there, so a hand is here the host's
//! own signal, as the Mac's monitor gives it. That is the want of a source, and these tests say nothing of it; they hold that, once the host is told, the way down to the adapter does not lose it.

use super::seams::{Cut, Deed, Pass};
use super::*;
use crate::screen::attended::{Event, Signal};
use std::sync::Weak;

/// A hand of the person's, and what it does as the host hears of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Hand {
    /// The mouse or the keyboard, as the monitor of a host tells it.
    Moved,
    /// The Pause of the strip.
    Paused,
    /// The agent holds itself back.
    Agent,
    /// The person takes the lease back.
    Stopped,
}

pub(super) const HANDS: [Hand; 4] = [Hand::Moved, Hand::Paused, Hand::Agent, Hand::Stopped];

impl Hand {
    pub(super) fn lands(self, live: Weak<Live>) -> Deed {
        Box::new(move || {
            let Some(live) = live.upgrade() else { return };
            match self {
                Hand::Moved => {
                    live.controller().signal(Signal::ManualInput);
                }
                Hand::Paused => live.hold(THREAD),
                Hand::Agent => {
                    live.call(THREAD, &json!({ "op": "pause" }));
                }
                Hand::Stopped => live.take_back(),
            }
        })
    }
}

// ---- the walks and the runs -----------------------------------------------------------------------------------------------------

/// The window not yet lent: the walk makes the lease.
pub(super) fn before_the_yes() -> Session {
    opened(World::new())
}

pub(super) fn with_the_lease_lent() -> Session {
    lent(Authority::Do)
}

/// The lease held back by the person, and the person about to say go on.
pub(super) fn with_the_lease_held() -> Session {
    let session = lent(Authority::Do);
    looked(&session);
    session.live.hold(THREAD);
    session
}

/// The agent looks, points at the Save button and presses it: three calls, each with the frame of the look. A call that is refused does not end the walk: the agent goes on with what it has, as an agent does.
pub(super) fn the_agent_works(session: &Session) {
    let _ = said(session, &json!({ "op": "preview" }));
    for op in ["show", "act"] {
        if let Some(frame) = frame_of(session) {
            let mut call = json!({ "op": op, "frame": frame, "selector": { "id": "2" } });
            if op == "act" {
                call["action"] = json!({ "kind": "press" });
            }
            let _ = said(session, &call);
        }
    }
}

pub(super) fn the_person_lends_and_the_agent_works(session: &Session) {
    let _ = session.live.share(THREAD, WINDOW as u32, Authority::Do, 60_000);
    the_agent_works(session);
}

fn the_person_goes_on_and_the_agent_works(session: &Session) {
    let _ = session.live.go_on(THREAD);
    the_agent_works(session);
}

/// A walk: its name, where it starts, and what the agent and the person do in it.
pub(super) type Walk = (&'static str, fn() -> Session, fn(&Session));

/// Each walk with where it starts.
const WALKS: [Walk; 3] = [
    ("lend and work", before_the_yes, the_person_lends_and_the_agent_works),
    ("work", with_the_lease_lent, the_agent_works),
    ("go on and work", with_the_lease_held, the_person_goes_on_and_the_agent_works),
];

/// A walk from its start, with a hand that lands where `cut` says (none: no hand), and what was passed.
pub(super) fn walked(start: fn() -> Session, walk: fn(&Session), hand: Option<(Hand, Cut)>) -> (Session, Vec<Pass>) {
    let session = start();
    let live = Arc::downgrade(&session.live);
    session.seams.sees(move || live.upgrade().is_none_or(|live| live.controller().state(THREAD).lent.is_none_or(|lent| lent.held.is_some())));
    if let Some((hand, cut)) = hand {
        session.seams.cut(cut, hand.lands(Arc::downgrade(&session.live)));
    }
    session.seams.begin();
    walk(&session);
    session.seams.end();
    let trace = session.seams.trace();
    (session, trace)
}

/// What the adapter says of each lease that it holds.
pub(super) fn adapter_states(session: &Session) -> Vec<String> {
    session.world.adapter.locked().bindings.values().map(|binding| binding.state.word().to_string()).collect()
}

pub(super) fn done_in_the_world(session: &Session) -> usize {
    session.world.fake(|fake| fake.done.len())
}

/// Where the host, the door and the adapter stand, in a line.
pub(super) fn standing_of(session: &Session) -> String {
    format!("host {:?}, door {:?}, adapter {:?}", held(session), session.door.standing(), adapter_states(session))
}

/// The host holds the lease back, and the door and the adapter hold it with the host: nothing is shown or done until the person says go on.
pub(super) fn assert_held_together(session: &Session, spot: &str) {
    let stands = standing_of(session);
    assert!(held(session).is_some(), "{spot}: the host does not hold the lease back: {stands}");
    assert!(matches!(session.door.standing(), Standing::Paused(_)), "{spot}: {stands}");
    assert!(!adapter_states(session).iter().any(|state| state == "active"), "{spot}: {stands}");
    assert_eq!(session.world.fake(|fake| fake.lit), None, "{spot}: something is shown: {stands}");
}

/// What the agent's calls come to when the person's go on, or yes, is behind them: a look, and a press of the Save button.
pub(super) fn looks_and_presses(session: &Session) -> Result<(), String> {
    let looked = said(session, &json!({ "op": "preview" }));
    if !is_ok(&looked) {
        return Err(format!("the look is refused: {looked}"));
    }
    let frame = frame_of(session).ok_or("the host holds no frame after a look")?;
    let before = done_in_the_world(session);
    let pressed = said(session, &json!({ "op": "act", "frame": frame, "selector": { "id": "2" }, "action": { "kind": "press" } }));
    if !is_ok(&pressed) {
        return Err(format!("the press is refused: {pressed}"));
    }
    match done_in_the_world(session) - before {
        1 => Ok(()),
        done => Err(format!("{done} calls were made on elements for one press")),
    }
}

/// The person says go on, once, and the agent looks again and presses: the lease is the host's, the door's and the adapter's again.
pub(super) fn goes_on_and_works(session: &Session, spot: &str) {
    session.live.go_on(THREAD).unwrap_or_else(|why| panic!("{spot}: one go on is not enough: {}: {}", why.reason, standing_of(session)));
    assert_eq!(looks_and_presses(session), Ok(()), "{spot}: {}", standing_of(session));
    assert_eq!(held(session), None, "{spot}");
    assert_eq!(session.door.standing(), Standing::Running, "{spot}");
}

/// Whether the walk takes the pick of a window after the hand landed. The hand then came before the person's yes was taken, whatever it did was to the lease that this yes
/// replaces, and the yes that follows it is the person's own: a stop of that kind is the end of the old lease and is not the end of a yes that is said after it.
fn lands_before_the_pick(trace: &[Pass]) -> bool {
    let pick = |pass: &Pass| pass.place == "relay:pick:after";
    trace.iter().position(|pass| pass.place == "hand").is_some_and(|landed| !trace[..landed].iter().any(pick) && trace[landed..].iter().any(pick))
}

/// What must hold after a hand landed at instant `at` of a walk, and what the person can then do: the faults found, as lines (none where all holds).
pub(super) fn judge(session: &Session, trace: &[Pass], walk: &str, hand: Hand, at: usize) -> Vec<String> {
    let spot = format!("{walk}, {hand:?} at {at} [{}]", trace.get(at).map_or("?".to_string(), Pass::said));
    let say = |what: String| format!("{spot}: {what}");
    let mut faults = Vec::new();
    // Safe: nothing was shown or done while the host held the lease back or had none, and the world saw what the adapter said.
    for pass in trace.iter().filter(|pass| pass.blocked && pass.ok == Some(true)) {
        faults.push(say(format!("{} was let through while the host held the lease back", pass.place)));
    }
    let said_done = trace.iter().filter(|pass| pass.place == "gate:act:after" && pass.ok == Some(true)).count();
    if done_in_the_world(session) != said_done {
        faults.push(say(format!("the world saw {} calls on elements, and the adapter said {said_done}", done_in_the_world(session))));
    }
    if !session.world.fake(|fake| fake.violations.is_empty()) {
        faults.push(say("a call was made that the world's own rule refused".to_string()));
    }
    let standing = session.door.standing();
    if hand == Hand::Stopped && !lands_before_the_pick(trace) {
        // The person's stop is the end of it, in the host, the door and the adapter, and they can lend the window again.
        if lease_of(session).is_some() {
            faults.push(say("a lease stands after the person took it back".to_string()));
        }
        if !matches!(standing, Standing::Idle | Standing::Revoked) {
            faults.push(say(format!("the door stands at {standing:?} after the person took the lease back")));
        }
        let states = adapter_states(session);
        if states.iter().any(|state| state != "revoked") {
            faults.push(say(format!("the adapter holds a lease after the person took it back: {states:?}")));
        }
        if is_ok(&said(session, &json!({ "op": "preview" }))) {
            faults.push(say("the agent looked after the person took the lease back".to_string()));
        }
        session.world.fake(|fake| fake.raise(WINDOW));
        match session.live.share(THREAD, WINDOW as u32, Authority::Do, 60_000) {
            Err(refusal) => faults.push(say(format!("the window cannot be lent again after the stop: {}", refusal.reason))),
            Ok(_) => {
                if let Err(why) = looks_and_presses(session) {
                    faults.push(say(format!("after a new yes: {why}")));
                }
            }
        }
        return faults;
    }
    if lease_of(session).is_none() {
        faults.push(say("the lease ended and the person did not take it back".to_string()));
        return faults;
    }
    // In step: where the host holds the lease back the door holds it and the adapter has stopped its work.
    if let Some(why) = held(session) {
        if !matches!(standing, Standing::Paused(_)) {
            faults.push(say(format!("the host holds the lease back ({why:?}) and the door stands at {standing:?}")));
        }
        let states = adapter_states(session);
        if states.iter().any(|state| state == "active") {
            faults.push(say(format!("the host holds the lease back ({why:?}) and the adapter's lease is {states:?}")));
        }
    } else if standing == Standing::Paused(PausedBy::Asked) {
        // A door that holds the lease for a pause that was asked, while the host lets its lease run, is a hold that the person's go on has nothing to hand back from.
        faults.push(say(format!("the door holds the lease back for a pause that was asked and the host does not: {}", standing_of(session))));
    }
    // Alive: the person says go on, once or twice, and the agent looks again and works.
    let mut presses = 0;
    while held(session).is_some() && presses < 3 {
        presses += 1;
        let _ = session.live.go_on(THREAD);
    }
    if held(session).is_some() {
        faults.push(say("the person said go on three times and the lease is held back still".to_string()));
        return faults;
    }
    if presses > 2 {
        faults.push(say(format!("the person had to say go on {presses} times")));
    }
    if let Err(why) = looks_and_presses(session) {
        faults.push(say(format!("after the person's go on: {why}")));
    } else if session.door.standing() != Standing::Running {
        faults.push(say(format!("the door stands at {:?} after the go on", session.door.standing())));
    }
    faults
}

#[test]
fn a_walk_with_no_hand_works_once_and_never_holds_the_lease_back() {
    for (name, start, walk) in WALKS {
        let (session, trace) = walked(start, walk, None);
        let lines: Vec<String> = trace.iter().map(Pass::said).collect();
        assert_eq!(done_in_the_world(&session), 1, "{name}: the agent presses the button once: {lines:?}");
        assert!(trace.iter().all(|pass| !pass.blocked), "{name}: {lines:?}");
        assert_eq!(held(&session), None, "{name}");
        assert_eq!(session.door.standing(), Standing::Running, "{name}");
        assert!(adapter_states(&session).iter().all(|state| state == "active"), "{name}: {:?}", adapter_states(&session));
        assert!(trace.len() >= 16, "{name}: the walk crosses the relay and the adapter at each of its calls: {lines:?}");
        session.world.fake(|fake| assert!(fake.violations.is_empty(), "{name}"));
    }
}
#[test]
fn a_hand_that_lands_at_any_instant_of_any_walk_leaves_the_lease_safe_and_the_person_able_to_go_on_or_stop() {
    let mut runs = 0;
    let mut faults = Vec::new();
    for (name, start, walk) in WALKS {
        let (dry, trace) = walked(start, walk, None);
        drop(dry);
        for hand in HANDS {
            for at in 0..trace.len() {
                let (session, passed) = walked(start, walk, Some((hand, Cut::At(at))));
                faults.extend(judge(&session, &passed, name, hand, at));
                runs += 1;
            }
        }
    }
    assert!(runs >= 200, "every instant of every walk is tried: {runs} runs");
    assert!(faults.is_empty(), "{} faults in {runs} runs:\n{}", faults.len(), faults.join("\n"));
}

// ---- the way a hand goes --------------------------------------------------------------------------------------------------------

/// What the strip is told, as lines.
fn recorded(session: &Session) -> Arc<Mutex<Vec<String>>> {
    let told = Arc::new(Mutex::new(Vec::new()));
    let into = told.clone();
    session.live.controller().subscribe(move |event: &Event| into.locked().push(format!("{event:?}")));
    told
}

#[test]
fn a_hand_that_the_host_hears_goes_to_the_adapter_as_the_pause_that_the_relay_and_the_door_already_have() {
    let session = lent(Authority::Do);
    let lease = lease_of(&session).expect("lent");
    let told = recorded(&session);
    looked(&session);
    assert!(is_ok(&by_ref(&session, "show", 2)));
    assert_eq!(session.world.fake(|fake| fake.lit), Some(SAVE_AT));
    let (relayed, crossed) = (session.wire.asked.locked().len(), session.world.crossed.locked().len());

    assert!(session.live.controller().signal(Signal::ManualInput), "a lease that is not held back is held back by a hand");

    // The host holds the lease back for a hand, and for nothing else.
    assert_eq!(held(&session), Some(Pause::Manual));
    // One request crossed the relay, a pause; the door put it into the pause of boundary version 1 for the lease that is armed; the adapter held its lease and put out what it showed.
    let ops: Vec<Value> = session.wire.asked.locked()[relayed..].iter().map(|request| request["op"].clone()).collect();
    assert_eq!(ops, [json!("pause")]);
    let at_the_adapter: Vec<(Value, Value)> = session.world.crossed.locked()[crossed..].to_vec();
    assert_eq!(at_the_adapter.len(), 1, "{at_the_adapter:?}");
    let (asked, answered) = &at_the_adapter[0];
    assert_eq!((asked["op"].clone(), asked["lease"].clone(), asked["v"].clone()), (json!("pause"), json!(lease), json!(1)), "{asked}");
    assert!(is_ok(answered), "{answered}");
    assert_eq!(session.world.lease(&lease).map(|(state, _)| state), Some("paused".to_string()));
    assert_eq!(session.world.fake(|fake| fake.lit), None, "what was shown is put out");
    assert_eq!(session.door.standing(), Standing::Paused(PausedBy::Asked));
    session.world.nothing_was_done();
    // The strip was told once; and the poll, which takes the platform's word of the lease, does not give the hold another reason.
    session.live.poll();
    assert_eq!(held(&session), Some(Pause::Manual));
    let held_for: Vec<String> = told.locked().iter().filter(|event| event.starts_with("Held")).cloned().collect();
    assert_eq!(held_for.len(), 1, "{held_for:?}");
    assert!(held_for[0].contains("Manual"), "{held_for:?}");
    // The monitor of a host may send every input that it sees: the ones that follow cost the adapter nothing.
    for _ in 0..3 {
        assert!(!session.live.controller().signal(Signal::ManualInput));
    }
    assert_eq!((session.wire.asked.locked().len(), session.world.crossed.locked().len()), (relayed + 1, crossed + 1));
}

#[test]
fn each_hand_holds_or_ends_the_lease_the_door_and_the_adapter_follow_and_the_person_goes_on_from_a_hold() {
    for hand in HANDS {
        let session = lent(Authority::Do);
        let lease = lease_of(&session).expect("lent");
        looked(&session);
        assert!(is_ok(&by_ref(&session, "show", 2)));
        hand.lands(Arc::downgrade(&session.live))();
        let (why, standing, state) = match hand {
            Hand::Moved => (Some(Pause::Manual), Standing::Paused(PausedBy::Asked), "paused"),
            Hand::Paused => (Some(Pause::Person), Standing::Paused(PausedBy::Asked), "paused"),
            Hand::Agent => (Some(Pause::Agent), Standing::Paused(PausedBy::Asked), "paused"),
            Hand::Stopped => (None, Standing::Revoked, "revoked"),
        };
        assert_eq!(held(&session), why, "{hand:?}");
        assert_eq!(session.door.standing(), standing, "{hand:?}");
        assert_eq!(session.world.lease(&lease).map(|(state, _)| state), Some(state.to_string()), "{hand:?}");
        assert_eq!(session.world.fake(|fake| fake.lit), None, "{hand:?}: what was shown is put out");
        // The agent is refused at the host, and what is asked of the door behind the host is refused as well.
        let press = json!({ "op": "act", "frame": "f2", "selector": { "id": "2" }, "action": { "kind": "press" } });
        assert!(!is_ok(&said(&session, &press)), "{hand:?}");
        let behind = session.door.call(&relay_for(&lease, "act"));
        assert!(!is_ok(&behind), "{hand:?}: {behind}");
        session.world.nothing_was_done();
        if hand == Hand::Stopped {
            assert_eq!(lease_of(&session), None);
            continue;
        }
        // A hold is let go of by the person's word, and the agent looks again before it does anything.
        session.live.go_on(THREAD).unwrap_or_else(|why| panic!("{hand:?}: {}", why.reason));
        assert_eq!(held(&session), None, "{hand:?}");
        assert!(is_ok(&looked(&session)), "{hand:?}");
        assert!(is_ok(&by_ref(&session, "act", 2)), "{hand:?}");
        assert_eq!(done_in_the_world(&session), 1, "{hand:?}");
    }
}

#[test]
fn a_pause_that_the_adapter_makes_by_itself_is_the_hosts_with_the_next_request_and_a_poll_and_not_before() {
    let session = lent(Authority::Do);
    looked(&session);
    // The window leaves the front. Nothing listens for that on the host's side: the door and the host stand as they did.
    session.world.fake(|fake| fake.front = Some(OTHER));
    session.live.poll();
    assert_eq!((held(&session), session.door.standing()), (None, Standing::Running));
    // The agent's next call finds it out: it is refused and nothing is done, and what the door learned is the platform's word that the host's poll takes.
    let refused = by_ref(&session, "act", 2);
    assert_eq!(code_of(&refused), "paused", "{refused}");
    session.world.nothing_was_done();
    assert_eq!(held(&session), None, "the controller has not heard of it yet");
    assert_eq!(session.door.standing(), Standing::Paused(PausedBy::Focus));
    session.live.poll();
    assert_eq!(held(&session), Some(Pause::Focus));
    // From then on it is the host's: nothing passes until the person goes on.
    assert_eq!(code_of(&said(&session, &json!({ "op": "preview" }))), "paused");
    session.world.nothing_was_done();
}

// ---- a hand between the look, the pointing and the press ------------------------------------------------------------------------

#[test]
fn a_hand_between_the_look_the_pointing_and_the_press_stops_what_comes_next_and_what_was_done_before_it_stands() {
    // Where the hand lands in the agent's three calls (the place, and how many times the walk has passed it), and how many calls on elements the world has seen when all is over.
    let landings: [(&str, usize, usize); 13] = [
        ("relay:preview:after", 0, 0),
        ("relay:preview:before", 1, 0),
        ("relay:preview:after", 1, 0),
        ("relay:show:before", 0, 0),
        ("gate:show:before", 0, 0),
        ("gate:show:after", 0, 0),
        ("relay:show:after", 0, 0),
        ("relay:preview:after", 2, 0),
        ("relay:act:before", 0, 0),
        ("gate:show:before", 1, 0),
        ("gate:show:after", 1, 0),
        ("gate:act:before", 0, 0),
        ("gate:act:after", 0, 1),
    ];
    for (place, nth, done) in landings {
        for hand in [Hand::Moved, Hand::Paused, Hand::Agent] {
            let (session, _) = walked(with_the_lease_lent, the_agent_works, Some((hand, Cut::Place(place, nth))));
            let spot = format!("{hand:?} at {place} #{nth}");
            assert_eq!(done_in_the_world(&session), done, "{spot}: {}", standing_of(&session));
            assert_held_together(&session, &spot);
            session.world.fake(|fake| assert!(fake.violations.is_empty(), "{spot}"));
            if done == 0 {
                goes_on_and_works(&session, &spot);
            }
        }
    }
}

#[test]
fn the_hand_that_comes_with_the_persons_go_on_is_the_go_ons_own_and_the_next_one_holds_the_lease_again() {
    let places = ["relay:allow_resume:before", "relay:allow_resume:after", "relay:resume:before", "gate:resume:before", "gate:resume:after", "relay:resume:after"];
    for place in places {
        let (session, _) = walked(with_the_lease_held, the_person_goes_on_and_the_agent_works, Some((Hand::Moved, Cut::Place(place, 0))));
        assert_eq!(held(&session), None, "{place}: the person went on");
        assert_eq!(done_in_the_world(&session), 1, "{place}: and the agent worked: {}", standing_of(&session));
        assert!(session.live.controller().signal(Signal::ManualInput), "{place}: a hand after the go on holds the lease");
        assert_held_together(&session, place);
    }
}

// ---- what was said, seen or shown before a hold ------------------------------------------------------------------------------

#[test]
fn what_was_seen_or_shown_before_a_hold_is_not_there_to_work_after_the_go_on() {
    let session = lent(Authority::Do);
    let lease = lease_of(&session).expect("lent");
    looked(&session);
    assert!(is_ok(&by_ref(&session, "show", 2)));
    let old = frame_of(&session).expect("frame");
    assert_eq!(session.world.fake(|fake| fake.lit), Some(SAVE_AT));
    session.live.controller().signal(Signal::ManualInput);
    assert_eq!(session.world.fake(|fake| fake.lit), None, "the hand puts out what was shown");
    session.live.go_on(THREAD).expect("the person goes on");
    // Nothing shown comes back with the go on, and nothing of the old look is there to be named: not at the host, not at the door, not at the adapter.
    assert_eq!(session.world.fake(|fake| fake.lit), None);
    assert_eq!(frame_of(&session), None, "the host holds no frame");
    let host = said(&session, &json!({ "op": "act", "frame": old, "selector": { "id": "2" }, "action": { "kind": "press" } }));
    assert_eq!(code_of(&host), "stale", "{host}");
    let door = session.door.call(&relay(&session, "show", json!({ "frame": old, "selector": { "ref": 2 } })));
    assert_eq!(code_of(&door), "needs_lookup", "{door}");
    let (_, now) = session.world.lease(&lease).expect("the adapter holds the lease");
    let adapter = session.world.straight(&json!({
        "v": 1, "op": "act", "thread": THREAD, "lease": lease, "window": window_token(), "scope": "window", "generation": now, "frame": old,
        "selector": { "ref": 2 }, "action": { "kind": "invoke" },
    }));
    assert!(!is_ok(&adapter), "{adapter}");
    session.world.nothing_was_done();
    // Looking again is what puts the button there to be pressed.
    assert_eq!(looks_and_presses(&session), Ok(()));
}

/// A policy that asks for the person's own yes before the Delete button is pressed, and says yes to all else and to what carries a yes.
pub(super) fn asks_before_delete() -> Arc<dyn Policy> {
    Arc::new(|request: &Value| {
        if request["host"]["target"]["name"] == json!("Delete") && request["host"]["approval"].is_null() {
            Response::no(Code::NeedsApproval, "this cannot be undone").to_value()
        } else {
            Response::yes("allowed").to_value()
        }
    })
}

#[test]
fn a_yes_of_the_person_for_one_press_is_spent_by_a_hold_that_comes_before_the_press() {
    let session = opened_with(World::new(), asks_before_delete());
    session.live.share(THREAD, WINDOW as u32, Authority::Do, 60_000).expect("the person's yes is taken");
    looked(&session);
    assert_eq!(code_of(&by_ref(&session, "act", 5)), "needs_approval");
    let asked = session.live.controller().state(THREAD).asking.expect("the person is asked").id;
    session.live.controller().approve(THREAD, &asked).expect("the person says yes");
    // The yes is for the press that comes next. A hand comes first, and the person goes on.
    session.live.controller().signal(Signal::ManualInput);
    session.live.go_on(THREAD).expect("the person goes on");
    looked(&session);
    let again = by_ref(&session, "act", 5);
    assert_eq!(code_of(&again), "needs_approval", "{again}");
    session.world.nothing_was_done();
    // The person is asked again, and says yes again: the press is done, once.
    let asked = session.live.controller().state(THREAD).asking.expect("the person is asked again").id;
    session.live.controller().approve(THREAD, &asked).expect("the person says yes again");
    assert!(is_ok(&by_ref(&session, "act", 5)));
    assert_eq!(session.world.fake(|fake| fake.done.clone()), [(WINDOW, vec![42, 5], Do::Invoke)]);
}

// ---- stop and revoke, whatever the evidence has come to --------------------------------------------------------------------------

/// What the evidence of a lease has come to, by a name, and what makes it so.
type Staleness = (&'static str, fn(&Session));

#[test]
fn the_persons_stop_ends_the_lease_whatever_the_evidence_has_come_to() {
    let staleness: [Staleness; 8] = [
        ("the look is old", |session| {
            looked(session);
        }),
        ("the lease is held", |session| session.live.hold(THREAD)),
        ("the window moved", |session| session.world.fake(|fake| fake.window_mut(WINDOW).rect = Rect::new(90, 90, 800, 600))),
        ("the window is covered", |session| session.world.fake(|fake| fake.raise(OTHER))),
        ("the time is over", |session| session.world.fake(|fake| fake.now += 61_000)),
        ("the program was replaced", |session| session.world.fake(|fake| fake.program_mut(2000).started += 1)),
        ("the adapter lost what it held", |session| *session.world.adapter.locked() = Adapter::new(Fake::new(), session.world.halts)),
        ("the person's go on was said and not used", |session| {
            session.live.hold(THREAD);
            session.door.allow_resume();
        }),
    ];
    for (what, make) in staleness {
        let session = lent(Authority::Do);
        let lease = lease_of(&session).expect("lent");
        looked(&session);
        assert!(is_ok(&by_ref(&session, "show", 2)));
        make(&session);
        session.live.take_back();
        assert_eq!(lease_of(&session), None, "{what}");
        assert_eq!(session.door.standing(), Standing::Revoked, "{what}");
        let in_the_adapter = session.world.lease(&lease).map(|(state, _)| state);
        assert!(matches!(in_the_adapter.as_deref(), Some("revoked") | None), "{what}: {in_the_adapter:?}");
        assert_eq!(session.world.fake(|fake| fake.lit), None, "{what}");
        assert!(!is_ok(&said(&session, &json!({ "op": "preview" }))), "{what}");
        assert!(!is_ok(&session.door.call(&relay_for(&lease, "resume"))), "{what}");
        session.world.nothing_was_done();
        // A new yes is a new lease, and nothing of the old one is in it.
        session.world.fake(|fake| fake.raise(WINDOW));
        session.live.share(THREAD, WINDOW as u32, Authority::Do, 60_000).expect("a new yes");
        assert_eq!(looks_and_presses(&session), Ok(()), "{what}");
    }
}

// ---- a pause that is late, a window that changes, a connection that is made again ------------------------------------------------------

#[test]
fn a_go_on_that_overtakes_the_pause_on_its_way_is_refused_and_the_pause_then_holds_everything() {
    let session = lent(Authority::Do);
    looked(&session);
    let outcome: Arc<Mutex<Option<Result<(), String>>>> = Arc::new(Mutex::new(None));
    let (live, into) = (Arc::downgrade(&session.live), outcome.clone());
    // The person's go on comes while the pause is on its way to the door, and is the first thing that the door hears.
    session.seams.late(
        "relay:pause:before",
        Box::new(move || {
            if let Some(live) = live.upgrade() {
                *into.locked() = Some(live.go_on(THREAD).map_err(|why| why.reason));
            }
        }),
    );
    session.seams.begin();
    let hand = session.live.clone();
    session.seams.as_a_hand(move || {
        hand.controller().signal(Signal::ManualInput);
    });
    session.seams.end();
    let first = outcome.locked().clone().expect("the go on came while the pause was on its way");
    assert!(first.is_err(), "the door was not held, and had nothing to hand back: {first:?}");
    assert_held_together(&session, "the pause arrived after the go on");
    session.world.nothing_was_done();
    goes_on_and_works(&session, "the next go on");
}

/// What the lease comes to when the person goes on after the window changed under the hold.
#[derive(Debug)]
enum After {
    /// The agent looks again and works.
    Works,
    /// The lease goes on and the window is not in front: the adapter holds it until it is, and the person goes on again.
    Covered,
    /// The window is not the one that was lent: the lease ends.
    Ended,
}

/// What happens to the window while the lease is held, by a name, and what the lease comes to when the person goes on after it.
type Change = (&'static str, fn(&mut Fake), After);

#[test]
fn a_window_that_changes_while_the_lease_is_held_is_not_worked_by_what_was_seen_before_and_goes_on_only_as_the_one_that_was_lent() {
    let changes: [Change; 4] = [
        ("moved", |fake| fake.window_mut(WINDOW).rect = Rect::new(90, 90, 800, 600), After::Works),
        ("a button was renamed", |fake| fake.element_mut(2).name = "Discard".into(), After::Works),
        ("another window was raised over it", |fake| fake.raise(OTHER), After::Covered),
        ("the program was replaced", |fake| fake.program_mut(2000).started += 1, After::Ended),
    ];
    for (what, change, after) in changes {
        let session = lent(Authority::Do);
        let lease = lease_of(&session).expect("lent");
        looked(&session);
        assert!(is_ok(&by_ref(&session, "show", 2)));
        let old = frame_of(&session).expect("frame");
        session.live.controller().signal(Signal::ManualInput);
        session.world.fake(change);
        let went = session.live.go_on(THREAD);
        // Whatever came of the go on, the look of before is no look, nothing is shown, and nothing was done.
        let by_old = said(&session, &json!({ "op": "act", "frame": old, "selector": { "id": "2" }, "action": { "kind": "press" } }));
        assert!(!is_ok(&by_old), "{what}: {by_old}");
        assert_eq!(session.world.fake(|fake| fake.lit), None, "{what}");
        session.world.nothing_was_done();
        match after {
            After::Works => {
                went.unwrap_or_else(|why| panic!("{what}: {}", why.reason));
                assert_eq!(looks_and_presses(&session), Ok(()), "{what}");
            }
            After::Covered => {
                // The adapter does not hand the lease back to a window that is not in front: the person's hold stands, and nothing is done, until it is.
                assert!(went.is_err(), "{what}");
                assert_held_together(&session, what);
                assert!(!is_ok(&said(&session, &json!({ "op": "preview" }))), "{what}");
                session.world.nothing_was_done();
                session.world.fake(|fake| fake.raise(WINDOW));
                goes_on_and_works(&session, what);
            }
            After::Ended => {
                assert!(went.is_err(), "{what}");
                assert_eq!(lease_of(&session), None, "{what}");
                assert_eq!(session.door.standing(), Standing::Revoked, "{what}");
                assert_eq!(session.world.lease(&lease).map(|(state, _)| state), Some("revoked".to_string()), "{what}");
            }
        }
    }
}

#[test]
fn a_thread_that_begins_again_while_the_lease_is_held_leaves_nothing_to_go_on_from() {
    let session = lent(Authority::Do);
    let lease = lease_of(&session).expect("lent");
    looked(&session);
    session.live.hold(THREAD);
    // The person's go on was said, and not used, when the agent was switched.
    session.door.allow_resume();
    session.live.thread_began(THREAD, "claude-code", &json!({}), true).expect("the Thread begins again");
    assert_eq!(lease_of(&session), None, "the lease ended with the agent that held it");
    assert_eq!(session.door.standing(), Standing::Idle);
    assert_eq!(session.world.lease(&lease).map(|(state, _)| state), Some("revoked".to_string()));
    assert_eq!(code_of(&session.door.call(&relay_for(&lease, "resume"))), "not_armed");
    assert!(!is_ok(&said(&session, &json!({ "op": "preview" }))), "no window is lent to the new agent");
    session.world.nothing_was_done();
    session.live.share(THREAD, WINDOW as u32, Authority::Do, 60_000).expect("a new yes");
    assert_eq!(looks_and_presses(&session), Ok(()));
}

#[test]
fn an_adapter_that_lost_what_it_held_cannot_be_handed_a_held_lease_back_and_the_persons_stop_ends_it() {
    let session = lent(Authority::Do);
    looked(&session);
    session.live.hold(THREAD);
    *session.world.adapter.locked() = Adapter::new(Fake::new(), session.world.halts);
    for _ in 0..2 {
        assert!(session.live.go_on(THREAD).is_err(), "the adapter knows of no lease to hand back");
        assert!(held(&session).is_some());
        assert!(!is_ok(&said(&session, &json!({ "op": "preview" }))));
        session.world.nothing_was_done();
    }
    session.live.take_back();
    assert_eq!((lease_of(&session), session.door.standing()), (None, Standing::Revoked));
    session.live.share(THREAD, WINDOW as u32, Authority::Do, 60_000).expect("a new yes");
    assert_eq!(looks_and_presses(&session), Ok(()));
}

// ---- a hold that comes after the person's go on --------------------------------------------------------------------------------

#[test]
fn a_go_on_that_the_person_said_is_spent_by_a_hold_that_comes_after_it() {
    let session = lent(Authority::Do);
    let lease = lease_of(&session).expect("lent");
    looked(&session);
    session.live.hold(THREAD);
    // The person says go on, and the host tells the door so. Before the host asks the door to hand the lease back, the agent holds itself back.
    session.door.allow_resume();
    assert!(is_ok(&said(&session, &json!({ "op": "pause" }))));
    let handed = session.door.call(&relay(&session, "resume", json!({})));
    assert_eq!(code_of(&handed), "paused", "an old go on does not hand back a lease that was held after it: {handed}");
    assert_eq!(session.world.lease(&lease).map(|(state, _)| state), Some("paused".to_string()));
    assert_eq!(session.door.standing(), Standing::Paused(PausedBy::Asked));
    session.world.nothing_was_done();
    // The person says it again, and it is then handed back.
    goes_on_and_works(&session, "a new go on");
}

#[test]
fn a_hold_that_comes_while_the_person_is_going_on_is_not_undone_by_the_go_on() {
    for hand in [Hand::Paused, Hand::Agent] {
        for place in ["relay:resume:before", "gate:resume:before", "gate:resume:after", "relay:resume:after"] {
            let (session, _) = walked(with_the_lease_held, the_person_goes_on_and_the_agent_works, Some((hand, Cut::Place(place, 0))));
            let spot = format!("{hand:?} at {place}");
            assert_held_together(&session, &spot);
            session.world.nothing_was_done();
            goes_on_and_works(&session, &spot);
        }
    }
}

// ---- a hand while the lease is being made --------------------------------------------------------------------------------------

#[test]
fn a_hold_that_comes_while_the_lease_is_being_made_holds_it_in_the_door_and_the_adapter_from_the_start() {
    for (hand, place) in [(Hand::Moved, "relay:arm:before"), (Hand::Paused, "gate:preview:before"), (Hand::Agent, "gate:preview:after")] {
        let (session, _) = walked(before_the_yes, the_person_lends_and_the_agent_works, Some((hand, Cut::Place(place, 0))));
        let spot = format!("{hand:?} at {place}");
        assert_held_together(&session, &spot);
        session.world.nothing_was_done();
        goes_on_and_works(&session, &spot);
    }
}

#[test]
fn a_stop_that_comes_before_the_door_is_armed_leaves_nothing_armed_in_the_door_or_the_adapter() {
    let (session, _) = walked(before_the_yes, the_person_lends_and_the_agent_works, Some((Hand::Stopped, Cut::Place("relay:arm:before", 0))));
    assert_eq!(lease_of(&session), None);
    assert!(matches!(session.door.standing(), Standing::Idle | Standing::Revoked), "{}", standing_of(&session));
    assert!(adapter_states(&session).iter().all(|state| state == "revoked"), "{}", standing_of(&session));
    assert!(!is_ok(&said(&session, &json!({ "op": "preview" }))));
    session.world.nothing_was_done();
    session.live.share(THREAD, WINDOW as u32, Authority::Do, 60_000).expect("a new yes");
    assert_eq!(looks_and_presses(&session), Ok(()));
}
