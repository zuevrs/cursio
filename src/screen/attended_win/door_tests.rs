//! The Windows door, driven by the real host: the assembly (`Live`), the controller, the relay that puts the controller's requests into the dialect that the door speaks, the
//! door, and the adapter behind it, over the fake Windows of the adapter's own tests.
//!
//! What stands in: the agent's port (`Port`), the policy (it says yes), and Windows (`Fake`). The tests follow a request from the agent to the evidence that comes back, through
//! preview, show and act, a pause and a go-on, a stop, a foreign target, a stale frame and a revoke. Whatever else a test finds out, it holds that nothing was done to an element of the
//! fake world that the person did not lend and the host did not let through.

use super::backend::{Do, Rect};
use super::door::{Boundary, Door, Gate, Named};
use super::fake_tests::{Fake, OTHER, SAVE_AT, WINDOW, mail_token, window_token};
use super::revoke::Halts;
use super::{Adapter, dispatch, wire};
use crate::screen::attended::rig::ALONE;
use crate::screen::attended::stand_in::Port;
use crate::screen::attended::{Adapter as Policy, Authority, Code, Consent, Live, Pause, PausedBy, Picked, Platform, Response, Standing, uninstall};
use crate::unpoisoned::Locked as _;
use serde_json::{Value, json};
use std::sync::{Arc, Mutex, MutexGuard};

mod edit_tests;
mod expiry_tests;
mod looks_tests;
mod pause_tests;
mod place_tests;
mod replace_tests;
mod seams;

use seams::Seams;

const THREAD: &str = "thread-1";

fn policy() -> Arc<dyn Policy> {
    Arc::new(|_: &Value| Response::yes("allowed").to_value())
}

/// What the adapter does to an answer that it is made to lie in: the request, and the true answer.
type Lie = fn(&Value, Value) -> Value;

/// The fake Windows behind the door: the adapter's boundary over `Fake`, as `handle` makes it (a stop is counted before it waits), and what crossed it.
struct World {
    adapter: Mutex<Adapter<Fake>>,
    halts: &'static Halts,
    crossed: Mutex<Vec<(Value, Value)>>,
    lie: Mutex<Option<Lie>>,
    /// The instants before and after each request of the adapter's, where a test lands a hand (`seams`).
    seams: Arc<Seams>,
}

impl World {
    fn new() -> World {
        let halts: &'static Halts = Box::leak(Box::new(Halts::new()));
        World { adapter: Mutex::new(Adapter::new(Fake::new(), halts)), halts, crossed: Mutex::new(Vec::new()), lie: Mutex::new(None), seams: Arc::new(Seams::default()) }
    }

    fn fake<R>(&self, change: impl FnOnce(&mut Fake) -> R) -> R {
        change(&mut self.adapter.locked().backend)
    }

    /// The words of what was asked of the adapter, in order.
    fn ops(&self) -> Vec<String> {
        self.crossed.locked().iter().map(|(request, _)| request["op"].as_str().unwrap_or("?").to_string()).collect()
    }

    fn last_request(&self) -> Value {
        self.crossed.locked().last().map(|(request, _)| request.clone()).expect("the adapter was asked")
    }

    /// Where the adapter says a lease stands, and the generation it holds for it.
    fn lease(&self, lease: &str) -> Option<(String, String)> {
        self.adapter.locked().bindings.get(lease).map(|binding| (binding.state.word().to_string(), binding.generation_word()))
    }

    /// A request made at the adapter by someone else than the door: it is not asked who.
    fn straight(&self, request: &Value) -> Value {
        dispatch(&mut *self.adapter.locked(), request)
    }

    fn nothing_was_done(&self) {
        assert!(self.fake(|fake| fake.done.is_empty()), "a call was made on an element of the world: {:?}", self.fake(|fake| fake.done.clone()));
    }
}

impl Gate for Arc<World> {
    fn call(&self, request: &Value) -> Value {
        let op = request["op"].as_str().unwrap_or("?").to_string();
        self.seams.pass(&format!("gate:{op}:before"), None);
        if wire::revoking(request).is_some() {
            self.halts.ask();
        }
        let reply = dispatch(&mut *self.adapter.locked(), request);
        let reply = match *self.lie.locked() {
            Some(lie) => lie(request, reply),
            None => reply,
        };
        self.crossed.locked().push((request.clone(), reply.clone()));
        self.seams.pass(&format!("gate:{op}:after"), Some(is_ok(&reply)));
        reply
    }

    fn name(&self, window: u32) -> Option<Named> {
        self.adapter.locked().named(window)
    }

    fn place(&self, lease: &str, window: &str, generation: &str) -> Option<crate::screen::attended::Rect> {
        self.adapter.locked().place_of(lease, window, generation)
    }

    fn front(&self, armed: &super::door::Armed, intent: super::door::Focus) -> Option<bool> {
        Some(self.adapter.locked().front_for(armed, intent))
    }

    fn now(&self) -> u64 {
        self.fake(|fake| fake.now)
    }
}

/// The door as the host's relay reaches it: every request is passed on, and kept as the relay made it.
struct Wire {
    door: Arc<Door<Arc<World>>>,
    asked: Mutex<Vec<Value>>,
    seams: Arc<Seams>,
}

impl Platform for Wire {
    fn windows_action(&self, call: &Value) -> Option<Value> {
        super::windows_link::action(self, call)
    }

    fn call(&self, request: &Value) -> Value {
        let op = request["op"].as_str().unwrap_or("?").to_string();
        self.seams.pass(&format!("relay:{op}:before"), None);
        self.asked.locked().push(request.clone());
        let reply = self.door.call(request);
        self.seams.pass(&format!("relay:{op}:after"), Some(is_ok(&reply)));
        reply
    }

    fn pick(&self, window: u32) -> Result<Picked, String> {
        let picked = self.door.pick(window);
        self.seams.pass("relay:pick:after", Some(picked.is_ok()));
        picked
    }

    fn arm(&self, thread: &str, lease: &str, picked: &Picked, acts: bool, seconds: u64) -> Result<(), String> {
        self.seams.pass("relay:arm:before", None);
        let armed = self.door.arm(thread, lease, picked, acts, seconds);
        self.seams.pass("relay:arm:after", Some(armed.is_ok()));
        armed
    }

    fn disarm(&self) {
        self.door.disarm();
    }

    fn revoke(&self) {
        self.door.revoke();
    }

    fn allow_resume(&self) {
        self.seams.pass("relay:allow_resume:before", None);
        self.door.allow_resume();
        self.seams.pass("relay:allow_resume:after", None);
    }

    fn standing(&self) -> Standing {
        self.door.standing()
    }

    fn window_place(&self, window: u32) -> Option<crate::screen::attended::Rect> {
        self.door.window_place(window)
    }
}

/// The assembly, open over the door and the fake Windows. The one controller of the process is this one until it is dropped.
struct Session {
    live: Arc<Live>,
    door: Arc<Door<Arc<World>>>,
    wire: Arc<Wire>,
    world: Arc<World>,
    seams: Arc<Seams>,
    _alone: MutexGuard<'static, ()>,
}

impl Drop for Session {
    fn drop(&mut self) {
        uninstall();
    }
}

fn opened(world: World) -> Session {
    opened_with(world, policy())
}

/// The same, with the policy that the host asks before it lets anything through.
fn opened_with(world: World, asks: Arc<dyn Policy>) -> Session {
    let alone = ALONE.locked();
    uninstall();
    let seams = world.seams.clone();
    let (world, port) = (Arc::new(world), Arc::new(Port::new()));
    let door = Arc::new(Door::new(world.clone()));
    let wire = Arc::new(Wire { door: door.clone(), asked: Mutex::new(Vec::new()), seams: seams.clone() });
    let live = Live::open(Consent::when(true), Some(asks), wire.clone(), port).expect("it opens");
    live.thread_began(THREAD, "claude-code", &json!({}), true).expect("the Thread is bound");
    Session { live, door, wire, world, seams, _alone: alone }
}

/// The fixture window, lent for a minute with the person's yes.
fn lent(authority: Authority) -> Session {
    let session = opened(World::new());
    session.live.share(THREAD, WINDOW as u32, authority, 60_000).expect("the person's yes is taken");
    session
}

/// What the agent's call comes to, as the agent reads it.
fn said(session: &Session, arguments: &Value) -> Value {
    let reply = session.live.call(THREAD, arguments);
    match reply["content"][0]["text"].as_str() {
        Some(text) => serde_json::from_str(text).unwrap_or(reply),
        None => reply,
    }
}

fn lease_of(session: &Session) -> Option<String> {
    session.live.controller().lease_of(THREAD)
}

fn held(session: &Session) -> Option<Pause> {
    session.live.controller().state(THREAD).lent.and_then(|lent| lent.held)
}

fn frame_of(session: &Session) -> Option<String> {
    session.live.controller().lease_facts(THREAD).and_then(|facts| facts.frame)
}

fn generation_of(session: &Session) -> Option<String> {
    session.live.controller().lease_facts(THREAD).map(|facts| facts.generation)
}

/// The word of a refusal as the host says it: at the top of the controller's own answer, under `evidence` in the tool's.
fn code_of(answer: &Value) -> String {
    if answer["ok"] == json!(true) {
        return "ok".to_string();
    }
    answer["evidence"]["code"].as_str().or_else(|| answer["code"].as_str()).unwrap_or("?").to_string()
}

fn is_ok(answer: &Value) -> bool {
    answer["ok"] == json!(true)
}

/// The agent looks, and the host holds the frame that comes back.
fn looked(session: &Session) -> Value {
    let answer = said(session, &json!({ "op": "preview" }));
    assert!(is_ok(&answer), "{answer}");
    answer
}

/// What the agent says to point at, or to press, the element with this number of the last look.
fn by_ref(session: &Session, op: &str, number: usize) -> Value {
    let frame = frame_of(session).expect("the host holds a frame");
    let mut arguments = json!({ "op": op, "frame": frame, "selector": { "id": number.to_string() } });
    if op == "act" {
        arguments["action"] = json!({ "kind": "press" });
    }
    said(session, &arguments)
}

/// A request as the host's relay makes it for the door, of the lease that is lent, with the keys of `more` over it.
fn relay(session: &Session, op: &str, more: Value) -> Value {
    let facts = session.live.controller().lease_facts(THREAD).expect("lent");
    let mut request = json!({ "v": 1, "op": op, "thread": THREAD, "lease": facts.id, "window": facts.window, "generation": facts.generation, "scope": "window" });
    for (key, value) in more.as_object().expect("an object") {
        request[key] = value.clone();
    }
    request
}

/// Every element of the tree that the host gave the agent, as its role and its name.
fn elements(tree: &Value, out: &mut Vec<(String, String)>) {
    if let Some(role) = tree["role"].as_str() {
        out.push((role.to_string(), tree["name"].as_str().unwrap_or_default().to_string()));
    }
    for child in tree["children"].as_array().into_iter().flatten() {
        elements(child, out);
    }
}

// ---- Go ----------------------------------------------------------------------------------------------------------------------

#[test]
fn go_names_the_window_arms_the_door_with_the_first_generation_and_the_agents_first_look_is_the_adapters_second() {
    let session = lent(Authority::Do);
    let lease = lease_of(&session).expect("the lease is lent");
    // The person's yes made the adapter's lease with one look, and the host's lease is of the same window and the same generation.
    assert_eq!(session.world.ops(), ["preview"]);
    assert_eq!(session.world.lease(&lease), Some(("active".to_string(), "g1".to_string())));
    assert_eq!((session.live.controller().lease_facts(THREAD).map(|facts| facts.window), generation_of(&session)), (Some(window_token()), Some("g1".to_string())));
    assert_eq!(session.door.standing(), Standing::Running);

    let seen = looked(&session);
    assert_eq!(session.world.ops(), ["preview", "preview"]);
    assert_eq!(session.world.last_request()["generation"], json!("g1"), "the adapter is asked for the generation it holds");
    // What the agent is given: the window's elements, in the words of the outline, and the frame that the host now holds. A secret has a name and no value.
    let mut told = Vec::new();
    elements(&seen["tree"]["root"], &mut told);
    assert!(told.contains(&("Button".to_string(), "Save".to_string())) && told.contains(&("Button".to_string(), "Delete".to_string())), "{told:?}");
    let text = seen.to_string();
    assert!(!text.contains("hunter2"), "a secret was told: {text}");
    assert!(text.contains("SecureTextField"), "{text}");
    assert_eq!(frame_of(&session).as_deref(), Some("f2"), "the frame is the adapter's own");
    assert_eq!(generation_of(&session).as_deref(), Some("g1"));
    session.world.nothing_was_done();
}

#[test]
fn go_is_refused_and_nothing_stays_lent_when_the_adapter_names_another_generation_than_the_pick() {
    let world = World::new();
    *world.lie.locked() = Some(|_, mut reply| {
        if reply["evidence"]["generation"].is_string() {
            reply["evidence"]["generation"] = json!("g9");
        }
        reply
    });
    let session = opened(world);
    let refusal = session.live.share(THREAD, WINDOW as u32, Authority::Do, 60_000).expect_err("the pick and the adapter do not meet");
    assert_eq!(refusal.code, Code::Failed);
    assert_eq!(lease_of(&session), None);
    assert_eq!(session.door.standing(), Standing::Idle);
    let asked = session.world.ops();
    assert_eq!(asked.first().map(String::as_str), Some("preview"));
    assert!(asked.contains(&"stop".to_string()), "the adapter's lease is stopped: {asked:?}");
    let stale = session.door.call(&json!({ "v": 1, "op": "preview", "thread": THREAD, "lease": "l", "window": window_token(), "scope": "window" }));
    assert_eq!(code_of(&stale), "not_armed");
    session.world.nothing_was_done();
}

#[test]
fn go_on_the_hosts_own_window_or_on_a_window_nobody_owns_is_refused_before_the_adapter_is_asked_to_look() {
    let world = World::new();
    world.fake(|fake| fake.program_mut(2000).image = "C:\\Apps\\Cursio\\Cursio.EXE".into());
    let session = opened(world);
    let refusal = session.live.share(THREAD, WINDOW as u32, Authority::Do, 60_000).expect_err("the host does not lend its own window");
    assert_eq!(refusal.code, Code::OwnWindow, "{}", refusal.reason);
    let refusal = session.live.share(THREAD, 0x999, Authority::Do, 60_000).expect_err("no program owns it");
    assert!(!refusal.reason.is_empty());
    assert!(session.world.ops().is_empty(), "the adapter was not asked to look: {:?}", session.world.ops());
    assert_eq!(session.door.standing(), Standing::Idle);
}

#[test]
fn over_the_shipped_boundary_no_window_can_be_named_and_nothing_is_served() {
    // The shared adapter of the process has no backend: it names nothing, and a door that stands over it is armed by no pick. This test sends it nothing that counts as a stop, for
    // the tests of the boundary count on it being quiet.
    let door = Door::new(Boundary);
    assert!(door.pick(WINDOW as u32).is_err(), "nothing is wired, so no window can be named");
    assert!(door.pick(OTHER as u32).is_err());
    for op in ["preview", "show", "act", "resume"] {
        let refused = door.call(&json!({
            "v": 1, "op": op, "thread": THREAD, "lease": "l1", "window": window_token(), "generation": "g1", "scope": "window",
            "frame": "f1", "selector": { "ref": 1 }, "action": "press",
        }));
        assert_eq!(code_of(&refused), "not_armed", "{op}: {refused}");
    }
    assert_eq!(door.standing(), Standing::Idle);
}
// ---- preview, show, act ------------------------------------------------------------------------------------------------------

#[test]
fn the_agent_points_at_a_button_and_presses_it_from_the_request_to_the_evidence_with_no_second_read_of_the_window() {
    let session = lent(Authority::Do);
    let seen = looked(&session);
    let mut told = Vec::new();
    elements(&seen["tree"]["root"], &mut told);
    assert!(told.contains(&("Button".to_string(), "Save".to_string())), "{told:?}");

    let frame = frame_of(&session).expect("the host holds the frame of the look");
    let pointed = by_ref(&session, "show", 2);
    assert!(is_ok(&pointed), "{pointed}");
    assert_eq!(frame_of(&session).as_ref(), Some(&frame), "pointing changes nothing in the window");
    assert_eq!(session.world.fake(|fake| fake.lit), Some(SAVE_AT), "the person is shown the element");
    session.world.nothing_was_done();
    // What the relay made of the agent's words: the element is named by its number, in the frame that was told.
    let on_the_wire = session.wire.asked.locked().iter().find(|request| request["op"] == json!("show")).cloned().expect("a show was asked");
    assert_eq!((on_the_wire["frame"].clone(), on_the_wire["scope"].clone()), (json!(frame), json!("window")), "{on_the_wire}");
    assert!(on_the_wire["selector"]["ref"] == json!(2) || on_the_wire["selector"]["ref"] == json!("2"), "{on_the_wire}");

    let pressed = by_ref(&session, "act", 2);
    assert!(is_ok(&pressed), "{pressed}");
    assert_eq!(pressed["evidence"]["target"]["name"], json!("Save"), "{pressed}");
    assert_eq!(session.world.fake(|fake| fake.done.clone()), [(WINDOW, vec![42, 2], Do::Invoke)]);
    assert_eq!(session.world.fake(|fake| fake.lit), None, "what was shown is off the screen once it was done");
    // The controller found the element with looks that the door answered itself: the adapter was asked to look twice, and to show and to act, and nothing else.
    assert_eq!(session.world.ops(), ["preview", "preview", "show", "show", "act"]);
    // The window changed by what was done: the host holds no frame, and the agent has to look again.
    assert_eq!(frame_of(&session), None);
    let again = said(&session, &json!({ "op": "act", "frame": frame, "selector": { "id": "2" }, "action": { "kind": "press" } }));
    assert!(!is_ok(&again), "{again}");
    // The door too holds no tree of the window as it was: a request behind the host's back, of the frame that was told, finds nothing to name.
    let behind = session.door.call(&relay(&session, "show", json!({ "frame": frame, "selector": { "ref": 2 } })));
    assert_eq!(code_of(&behind), "needs_lookup", "{behind}");
    assert_eq!(session.world.fake(|fake| fake.done.len()), 1);
    let fresh = looked(&session);
    assert!(is_ok(&fresh));
    assert!(is_ok(&by_ref(&session, "act", 5)), "a fresh look, and the next button");
    assert_eq!(session.world.fake(|fake| fake.done.len()), 2);
}

#[test]
fn the_agent_names_a_button_by_its_role_and_its_name_and_what_is_not_there_is_not_pressed() {
    let session = lent(Authority::Do);
    looked(&session);
    let frame = frame_of(&session).expect("frame");
    let click = |selector: Value| said(&session, &json!({ "op": "act", "frame": frame, "selector": selector, "action": { "kind": "press" } }));
    let missing = click(json!({ "role": "Button", "name": "Missing" }));
    assert!(!is_ok(&missing), "{missing}");
    assert_eq!(code_of(&missing), "not_found", "{missing}");
    let a_field_that_is_no_button = click(json!({ "role": "Button", "name": "Name" }));
    assert!(!is_ok(&a_field_that_is_no_button), "{a_field_that_is_no_button}");
    session.world.nothing_was_done();
    let delete = click(json!({ "role": "Button", "name": "Delete" }));
    assert!(is_ok(&delete), "{delete}");
    assert_eq!(session.world.fake(|fake| fake.done.clone()), [(WINDOW, vec![42, 5], Do::Invoke)]);
}

#[test]
fn what_the_relay_does_not_carry_is_refused_by_the_host_and_never_reaches_the_adapter() {
    let session = lent(Authority::Do);
    looked(&session);
    let before = session.world.ops();
    let frame = frame_of(&session).expect("frame");
    for action in [json!({ "kind": "type", "text": "x" }), json!({ "kind": "key", "keys": ["cmd-s"] }), json!({ "kind": "scroll", "lines": 3 })] {
        let answer = said(&session, &json!({ "op": "act", "frame": frame, "selector": { "id": "3" }, "action": action }));
        assert!(!is_ok(&answer), "{action}: {answer}");
    }
    let replay = said(&session, &json!({ "op": "replay", "frame": frame, "selector": { "id": "2" }, "action": { "kind": "press" } }));
    assert!(!is_ok(&replay), "{replay}");
    assert_eq!(session.world.ops(), before, "nothing of it crossed to the adapter");
    // Internal controller words and replay are not native door operations.
    for (op, more) in [("act", json!({ "frame": frame, "selector": { "ref": 3 }, "action": "type" })), ("replay", json!({}))] {
        let refused = session.door.call(&relay(&session, op, more));
        assert_eq!(code_of(&refused), "bad_request", "{op}: {refused}");
    }
    session.world.nothing_was_done();
}

// ---- pause and go on ---------------------------------------------------------------------------------------------------------

#[test]
fn a_pause_holds_the_lease_in_the_door_and_the_adapter_and_go_on_hands_it_back_with_the_hosts_generation_unchanged() {
    let session = lent(Authority::Do);
    let lease = lease_of(&session).expect("lent");
    looked(&session);
    session.live.hold(THREAD);
    assert!(held(&session).is_some(), "the host holds the lease");
    assert_eq!(session.world.lease(&lease).map(|(state, _)| state), Some("paused".to_string()));
    assert_eq!(session.door.standing(), Standing::Paused(PausedBy::Asked));
    let before = session.world.ops();
    let refused = said(&session, &json!({ "op": "preview" }));
    assert_eq!(code_of(&refused), "paused", "{refused}");
    // The door would refuse it too, if it were asked.
    assert_eq!(code_of(&session.door.call(&relay(&session, "preview", json!({})))), "paused");
    assert_eq!(session.world.ops(), before, "the adapter was not asked while the lease was held");

    session.live.go_on(THREAD).expect("the person says go on");
    assert_eq!(held(&session), None);
    assert_eq!(session.world.lease(&lease), Some(("active".to_string(), "g2".to_string())), "the adapter counted a new generation");
    assert_eq!(generation_of(&session).as_deref(), Some("g1"), "the host's lease is of the generation that it named, and is still lent");
    assert_eq!(lease_of(&session).as_deref(), Some(lease.as_str()));
    assert_eq!(session.door.standing(), Standing::Running);
    // The agent looks again, and the request that the adapter is given is for the generation that it holds.
    looked(&session);
    assert_eq!(session.world.last_request()["generation"], json!("g2"));
    assert_eq!(generation_of(&session).as_deref(), Some("g1"));
    assert!(is_ok(&by_ref(&session, "act", 2)));
    assert_eq!(session.world.fake(|fake| fake.done.len()), 1);
}

#[test]
fn go_on_is_the_persons_to_say_and_goes_through_once() {
    let session = lent(Authority::Do);
    let lease = lease_of(&session).expect("lent");
    looked(&session);
    // Not held: there is nothing to hand back, and a person's go-on does not stay for later.
    session.door.allow_resume();
    session.live.hold(THREAD);
    let resumed = session.door.call(&relay(&session, "resume", json!({})));
    assert_eq!(code_of(&resumed), "paused", "the host's own go-on is what allows it: {resumed}");
    assert_eq!(session.world.lease(&lease).map(|(state, _)| state), Some("paused".to_string()));
    session.door.allow_resume();
    let resumed = session.door.call(&relay(&session, "resume", json!({})));
    assert!(is_ok(&resumed), "{resumed}");
    assert_eq!(resumed["evidence"]["generation"], json!("g1"), "the door tells the host its own generation");
    assert_eq!(session.world.lease(&lease), Some(("active".to_string(), "g2".to_string())));
    // Held again, the same permission is not there for a second time.
    assert!(is_ok(&session.door.call(&relay(&session, "pause", json!({})))));
    let again = session.door.call(&relay(&session, "resume", json!({})));
    assert_eq!(code_of(&again), "paused", "{again}");
    assert_eq!(session.world.lease(&lease).map(|(state, _)| state), Some("paused".to_string()));
}

#[test]
fn a_pause_or_a_stop_is_read_loosely_and_never_refused_by_the_door() {
    let session = lent(Authority::Do);
    let lease = lease_of(&session).expect("lent");
    looked(&session);
    // Without a version, with a lease that is no word, with a key that is none of the door's: it is still a pause, and still ends the work.
    for request in [json!({ "op": "pause" }), json!({ "op": "pause", "lease": 7, "what": "ever" })] {
        let answer = session.door.call(&request);
        assert!(is_ok(&answer), "{request}: {answer}");
        assert_eq!(session.world.lease(&lease).map(|(state, _)| state), Some("paused".to_string()));
        assert_eq!(session.door.standing(), Standing::Paused(PausedBy::Asked));
    }
    let answer = session.door.call(&json!({ "op": "stop", "lease": [1] }));
    assert!(is_ok(&answer), "{answer}");
    assert_eq!(session.world.lease(&lease).map(|(state, _)| state), Some("revoked".to_string()));
    assert_eq!(session.door.standing(), Standing::Revoked);
    assert_eq!(code_of(&session.door.call(&json!("stop"))), "bad_request", "what is no object is no stop, and no look either");
    session.world.nothing_was_done();
}
// ---- stop and revoke ---------------------------------------------------------------------------------------------------------

#[test]
fn the_person_takes_the_lease_back_and_nothing_that_was_shown_armed_or_held_outlives_it() {
    let session = lent(Authority::Do);
    let lease = lease_of(&session).expect("lent");
    looked(&session);
    assert!(is_ok(&by_ref(&session, "show", 2)));
    assert_eq!(session.world.fake(|fake| fake.lit), Some(SAVE_AT));
    let frame = frame_of(&session).expect("frame");
    session.live.take_back();
    assert_eq!(session.world.fake(|fake| fake.lit), None, "the frame on the screen is gone");
    assert_eq!(session.world.lease(&lease).map(|(state, _)| state), Some("revoked".to_string()));
    assert_eq!(session.door.standing(), Standing::Revoked);
    assert_eq!(lease_of(&session), None);
    // The agent has no lease; the door refuses even what is asked of it behind the host; and the adapter, asked straight, does not act on what was shown.
    let said_again = said(&session, &json!({ "op": "preview" }));
    assert!(!is_ok(&said_again), "{said_again}");
    for op in ["preview", "show", "act", "resume"] {
        let refused = session.door.call(&json!({
            "v": 1, "op": op, "thread": THREAD, "lease": lease, "window": window_token(), "generation": "g1", "scope": "window",
            "frame": frame, "selector": { "ref": 2 }, "action": "press",
        }));
        assert_eq!(code_of(&refused), "revoked", "{op}: {refused}");
    }
    let straight = session.world.straight(&json!({
        "v": 1, "op": "act", "thread": THREAD, "lease": lease, "window": window_token(), "scope": "window", "generation": "g1", "frame": frame,
        "selector": { "ref": 2 }, "action": { "kind": "invoke" },
    }));
    assert_eq!(code_of_adapter(&straight), "revoked", "{straight}");
    session.world.nothing_was_done();
}

fn code_of_adapter(answer: &Value) -> String {
    answer["evidence"]["code"].as_str().unwrap_or("?").to_string()
}

#[test]
fn a_revoke_or_a_disarm_of_the_host_stops_the_adapters_lease_by_itself_and_what_it_shows() {
    for revoking in [true, false] {
        let session = lent(Authority::Do);
        let lease = lease_of(&session).expect("lent");
        looked(&session);
        assert!(is_ok(&by_ref(&session, "show", 2)));
        assert_eq!(session.world.fake(|fake| fake.lit), Some(SAVE_AT));
        // Not through the relay: what the host does to the platform itself, when the person takes the lease back or the lease ends.
        if revoking {
            session.door.revoke();
        } else {
            session.door.disarm();
        }
        assert_eq!(session.world.lease(&lease).map(|(state, _)| state), Some("revoked".to_string()));
        assert_eq!(session.world.fake(|fake| fake.lit), None, "what was shown is dropped");
        let (standing, word) = if revoking { (Standing::Revoked, "revoked") } else { (Standing::Idle, "not_armed") };
        assert_eq!(session.door.standing(), standing);
        assert_eq!(code_of(&session.door.call(&relay_for(&lease, "preview"))), word);
        session.world.nothing_was_done();
    }
}

#[test]
fn the_agents_stop_ends_the_lease_in_the_door_and_the_adapter() {
    let session = lent(Authority::Do);
    let lease = lease_of(&session).expect("lent");
    looked(&session);
    let stopped = said(&session, &json!({ "op": "stop" }));
    assert!(is_ok(&stopped), "{stopped}");
    assert_eq!(session.world.lease(&lease).map(|(state, _)| state), Some("revoked".to_string()));
    assert_eq!(session.door.standing(), Standing::Revoked);
    assert!(!is_ok(&said(&session, &json!({ "op": "preview" }))));
    assert_eq!(code_of(&session.door.call(&relay_for(&lease, "preview"))), "revoked");
    session.world.nothing_was_done();
}

/// A request of the relay's making for a lease that the host no longer holds.
fn relay_for(lease: &str, op: &str) -> Value {
    json!({ "v": 1, "op": op, "thread": THREAD, "lease": lease, "window": window_token(), "generation": "g1", "scope": "window" })
}

#[test]
fn a_stop_that_comes_while_an_act_is_under_way_is_honoured_at_the_last_instant_and_nothing_is_done() {
    let session = lent(Authority::Do);
    looked(&session);
    // The reads so far: the first look, the look of the agent. The next one is the show's, the one after it the act's: the person says stop right after that one.
    let halts = session.world.halts;
    session.world.fake(|fake| {
        fake.on_read = Some(Box::new(move |_, reads| {
            if reads == 4 {
                halts.ask();
            }
        }));
    });
    let answer = by_ref(&session, "act", 2);
    assert!(!is_ok(&answer), "{answer}");
    assert_eq!(code_of(&answer), "paused", "the person's word is a hold for the host: {answer}");
    session.world.nothing_was_done();
    session.live.take_back();
    assert_eq!(session.world.fake(|fake| fake.lit), None);
    session.world.nothing_was_done();
}

// ---- a target that is not the lent one ---------------------------------------------------------------------------------------

#[test]
fn an_element_of_another_program_in_the_window_is_not_in_the_tree_and_cannot_be_named() {
    let session = lent(Authority::Do);
    // What the door tells the relay: the elements of the program that was lent, and a line that says how many were left out.
    let outline = session.door.call(&relay(&session, "preview", json!({})));
    let outline = outline["tree"].as_str().expect("an outline").to_string();
    assert!(outline.contains("... (2 more elements left out)") && !outline.contains("Pay") && !outline.contains("Web"), "{outline}");
    let seen = looked(&session);
    let mut told = Vec::new();
    elements(&seen["tree"]["root"], &mut told);
    assert!(told.iter().all(|(_, name)| name != "Pay" && name != "Web"), "{told:?}");
    let frame = frame_of(&session).expect("frame");
    for selector in [json!({ "role": "Button", "name": "Pay" }), json!({ "id": "6" }), json!({ "id": "8" })] {
        let answer = said(&session, &json!({ "op": "act", "frame": frame, "selector": selector, "action": { "kind": "press" } }));
        assert!(!is_ok(&answer), "{selector}: {answer}");
        assert_eq!(code_of(&answer), "not_found", "{selector}: {answer}");
    }
    let before = session.world.ops();
    for selector in [json!({ "ref": 8 }), json!({ "role": "Button", "label": "Pay" })] {
        let found = session.door.call(&relay(&session, "preview", json!({ "frame": frame, "selector": selector })));
        assert_eq!(code_of(&found), "no_element", "{found}");
    }
    assert_eq!(session.world.ops(), before);
    session.world.nothing_was_done();
}

#[test]
fn a_request_of_another_thread_lease_window_scope_or_generation_never_reaches_the_adapter() {
    let session = lent(Authority::Do);
    looked(&session);
    let frame = frame_of(&session).expect("frame");
    let before = session.world.ops();
    let mail = mail_token();
    let wrong = [
        ("window", json!({ "window": mail }), "context_mismatch"),
        ("lease", json!({ "lease": "someone-elses" }), "context_mismatch"),
        ("thread", json!({ "thread": "thread-2" }), "context_mismatch"),
        ("scope", json!({ "scope": "display" }), "scope"),
        ("generation", json!({ "generation": "g2" }), "stale_frame"),
    ];
    for op in ["preview", "show", "act"] {
        for (what, more, word) in &wrong {
            let mut request = relay(&session, op, json!({ "frame": frame, "selector": { "ref": 2 }, "action": "press" }));
            for (key, value) in more.as_object().expect("an object") {
                request[key] = value.clone();
            }
            let refused = session.door.call(&request);
            assert_eq!(code_of(&refused), *word, "{op} with another {what}: {refused}");
        }
    }
    assert_eq!(session.world.ops(), before, "not one of them was passed on");
    session.world.nothing_was_done();
    assert!(session.world.fake(|fake| fake.lit).is_none());
}

#[test]
fn a_lease_that_was_lent_for_looking_cannot_act_in_the_door_either_and_may_point() {
    let session = lent(Authority::View);
    looked(&session);
    let by_the_agent = by_ref(&session, "act", 2);
    assert!(!is_ok(&by_the_agent), "{by_the_agent}");
    let frame = frame_of(&session).expect("frame");
    let by_the_relay = session.door.call(&relay(&session, "act", json!({ "frame": frame, "selector": { "ref": 2 }, "action": "press" })));
    assert_eq!(code_of(&by_the_relay), "view_only", "{by_the_relay}");
    session.world.nothing_was_done();
    let pointed = by_ref(&session, "show", 2);
    assert!(is_ok(&pointed), "{pointed}");
    assert_eq!(session.world.fake(|fake| fake.lit), Some(SAVE_AT));
    session.world.nothing_was_done();
}

#[test]
fn a_secret_is_not_told_pointed_at_or_worked_by_the_door_or_the_host() {
    let session = lent(Authority::Do);
    let seen = looked(&session);
    assert!(!seen.to_string().contains("hunter2"));
    let frame = frame_of(&session).expect("frame");
    for op in ["show", "act"] {
        let answer = by_ref(&session, op, 4);
        assert!(!is_ok(&answer), "{op}: {answer}");
    }
    // The door itself keeps from a secret what the adapter would still let it point at (a field is shown to be focused, as a person is asked to type in it).
    for (op, more) in [("act", json!({ "frame": frame, "selector": { "ref": 4 }, "action": "press" })), ("show", json!({ "frame": frame, "selector": { "ref": 4 } }))] {
        let by_the_relay = session.door.call(&relay(&session, op, more));
        assert_eq!(code_of(&by_the_relay), "secret_field", "{op}: {by_the_relay}");
    }
    assert_eq!(session.world.fake(|fake| fake.lit), None);
    session.world.nothing_was_done();
}

#[test]
fn keys_that_claim_a_yes_are_not_read_and_what_the_adapter_is_asked_is_made_from_the_persons_yes_alone() {
    let session = lent(Authority::View);
    looked(&session);
    let frame = frame_of(&session).expect("frame");
    // A request that says that the person agreed, or carries the host's own words, is a request of a lease that was lent to look: the door does not read those keys.
    let claims = json!({
        "frame": frame, "selector": { "ref": 2 }, "action": "press",
        "acts": true, "consent": "yes", "approval": "yes", "authority": "do", "host": { "approval": "yes", "authority": "do" },
    });
    let refused = session.door.call(&relay(&session, "act", claims.clone()));
    assert_eq!(code_of(&refused), "view_only", "{refused}");
    session.world.nothing_was_done();
    // And what it asks of the adapter has the keys of the boundary and no others, whatever the request had.
    let pointed = session.door.call(&relay(&session, "show", claims));
    assert!(is_ok(&pointed), "{pointed}");
    let asked = session.world.last_request();
    let mut keys: Vec<&str> = asked.as_object().expect("an object").keys().map(String::as_str).collect();
    keys.sort_unstable();
    assert_eq!(keys, ["action", "frame", "generation", "lease", "op", "scope", "selector", "thread", "v", "window"], "{asked}");
}
// ---- a stale frame -----------------------------------------------------------------------------------------------------------

#[test]
fn a_stale_frame_is_refused_by_the_host_by_the_door_and_by_the_adapter_each_in_its_own_words() {
    let session = lent(Authority::Do);
    looked(&session);
    let old = frame_of(&session).expect("frame");
    looked(&session);
    let new = frame_of(&session).expect("frame");
    assert_ne!(old, new);
    // The host: the agent names the frame it read first.
    let host = said(&session, &json!({ "op": "act", "frame": old, "selector": { "id": "2" }, "action": { "kind": "press" } }));
    assert_eq!(code_of(&host), "stale", "{host}");
    // The door, asked behind the host: it is not the tree that it told last.
    let before = session.world.ops();
    let door = session.door.call(&relay(&session, "show", json!({ "frame": old, "selector": { "ref": 2 } })));
    assert_eq!(code_of(&door), "stale_frame", "{door}");
    assert_eq!(session.world.ops(), before);
    // The adapter: the window moved after the look, so the tree is not the window's now.
    session.world.fake(|fake| fake.window_mut(WINDOW).rect = Rect::new(300, 300, 800, 600));
    let adapter = by_ref(&session, "act", 2);
    assert!(!is_ok(&adapter), "{adapter}");
    assert_eq!(code_of(&adapter), "stale", "{adapter}");
    session.world.nothing_was_done();
    // Nothing is left to name until the agent looks again, and then it can.
    let no_tree = session.door.call(&relay(&session, "preview", json!({ "frame": new, "selector": { "ref": 2 } })));
    assert_eq!(code_of(&no_tree), "needs_lookup", "{no_tree}");
    session.world.fake(|fake| fake.window_mut(WINDOW).rect = Rect::new(100, 100, 800, 600));
    looked(&session);
    assert!(is_ok(&by_ref(&session, "act", 2)));
}

// ---- what the adapter says of its own lease ----------------------------------------------------------------------------------

#[test]
fn a_window_that_leaves_the_front_holds_the_lease_in_the_host_and_goes_on_when_the_person_says_so() {
    let session = lent(Authority::Do);
    looked(&session);
    // A look does not need the window in front; showing and acting do, and the adapter holds the lease when it is not.
    session.world.fake(|fake| fake.front = Some(OTHER));
    let refused = by_ref(&session, "act", 2);
    assert_eq!(code_of(&refused), "paused", "{refused}");
    session.world.nothing_was_done();
    assert_eq!(session.door.standing(), Standing::Paused(PausedBy::Focus));
    session.live.poll();
    assert_eq!(held(&session), Some(Pause::Focus), "the host holds the lease for the platform");
    session.world.fake(|fake| fake.front = Some(WINDOW));
    session.live.go_on(THREAD).expect("the person says go on");
    assert_eq!(held(&session), None);
    assert_eq!(generation_of(&session).as_deref(), Some("g1"));
    looked(&session);
    assert!(is_ok(&by_ref(&session, "act", 2)));
}

#[test]
fn a_program_that_is_replaced_ends_the_lease_in_the_host_and_in_the_door() {
    let session = lent(Authority::Do);
    let lease = lease_of(&session).expect("lent");
    looked(&session);
    session.world.fake(|fake| fake.program_mut(2000).started += 1);
    let refused = said(&session, &json!({ "op": "preview" }));
    assert_eq!(code_of(&refused), "window_gone", "{refused}");
    assert_eq!(lease_of(&session), None, "the host ended the lease on the word");
    assert_eq!(session.world.lease(&lease).map(|(state, _)| state), Some("revoked".to_string()));
    assert_eq!(session.door.standing(), Standing::Revoked);
    assert_eq!(code_of(&session.door.call(&relay_for(&lease, "preview"))), "revoked");
    session.world.nothing_was_done();
}

#[test]
fn a_window_that_turns_protected_ends_the_lease_and_the_host_learns_it_from_the_door_at_its_next_poll() {
    let session = lent(Authority::Do);
    let lease = lease_of(&session).expect("lent");
    looked(&session);
    session.world.fake(|fake| fake.program_mut(2000).elevated = true);
    let refused = said(&session, &json!({ "op": "preview" }));
    assert!(!is_ok(&refused), "{refused}");
    assert_eq!(session.world.lease(&lease).map(|(state, _)| state), Some("revoked".to_string()));
    assert_eq!(session.door.standing(), Standing::Revoked);
    session.live.poll();
    assert_eq!(lease_of(&session), None, "the platform's word ended the host's lease");
    session.world.nothing_was_done();
}

fn other_window(_: &Value, mut reply: Value) -> Value {
    if reply["evidence"]["frame"].is_string() {
        reply["evidence"]["window"] = json!(mail_token());
    }
    reply
}

fn other_generation(_: &Value, mut reply: Value) -> Value {
    if reply["evidence"]["frame"].is_string() {
        reply["evidence"]["generation"] = json!("g7");
    }
    reply
}

#[test]
fn an_adapter_that_speaks_of_another_window_or_generation_than_the_lent_one_ends_the_lease() {
    for lie in [other_window as Lie, other_generation as Lie] {
        let session = lent(Authority::Do);
        let lease = lease_of(&session).expect("lent");
        // The first look of the person's yes was told the truth, and the next is not.
        *session.world.lie.locked() = Some(lie);
        let refused = said(&session, &json!({ "op": "preview" }));
        assert_eq!(code_of(&refused), "window_gone", "{refused}");
        assert_eq!(lease_of(&session), None);
        assert_eq!(session.world.lease(&lease).map(|(state, _)| state), Some("revoked".to_string()));
        assert_eq!(session.door.standing(), Standing::Revoked);
        session.world.nothing_was_done();
    }
}

// ---- the door's own yes ------------------------------------------------------------------------------------------------------

#[test]
fn a_door_that_is_not_armed_or_whose_time_is_over_serves_nothing() {
    let world = Arc::new(World::new());
    let door = Door::new(world.clone());
    let asked = relay_for("l1", "preview");
    assert_eq!(code_of(&door.call(&asked)), "not_armed");
    let picked = door.pick(WINDOW as u32).expect("the fixture window is named");
    assert_eq!((picked.app.as_str(), picked.title.as_str(), picked.generation.as_str()), ("notes", "Notes", "g1"));
    assert_eq!(picked.window, window_token());
    door.arm(THREAD, "l1", &picked, true, 30).expect("armed");
    assert!(is_ok(&door.call(&asked)));
    world.fake(|fake| fake.now += 31_000);
    assert_eq!(code_of(&door.call(&asked)), "expired");
    assert_eq!(world.lease("l1").map(|(state, _)| state), Some("revoked".to_string()), "the adapter's lease is stopped with it");
    assert_eq!(code_of(&door.call(&asked)), "revoked");
    // A lease is not armed for nobody, for no time, or for another window than the one that was picked.
    assert!(door.arm("", "l2", &picked, true, 30).is_err());
    assert!(door.arm(THREAD, "l2", &picked, true, 0).is_err());
}
