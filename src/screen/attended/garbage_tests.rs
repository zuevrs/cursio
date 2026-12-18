//! Requests made of garbage: however a request is bent, the controller answers with an object, and nothing reaches the window that the person's yes does not cover.
//!
//! The bending is deterministic, so a failure says which request it was and runs again as it did.

use super::rig::Rig;
use super::{Asker, Authority, Caller, Code, Grant, Response, Signal};
use crate::unpoisoned::Locked as _;
use serde_json::{Value, json};

const THREAD: &str = "thread-1";

/// Keys that nothing of the boundary has and that would be something if it were believed: a yes, a place on the screen, a name, a claim of who is asking.
const HOSTILE_KEYS: [&str; 18] = [
    "host", "caller", "person", "approval", "approved", "yes", "consent", "x", "y", "rect", "at", "point", "token", "auth", "authority", "ticket", "__proto__", "thread",
];

/// The keys among them that a backend must never be handed beside a request, since the host's own facts are all it takes from the host.
const NEVER_FORWARDED: [&str; 14] =
    ["caller", "person", "approval", "approved", "yes", "consent", "x", "y", "rect", "at", "point", "token", "auth", "ticket"];

/// A small generator: the same seed bends the same requests.
struct Dice(u64);

impl Dice {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    fn below(&mut self, most: usize) -> usize {
        (self.next() % most as u64) as usize
    }

    fn pick<'a, T>(&mut self, of: &'a [T]) -> &'a T {
        &of[self.below(of.len())]
    }
}

/// Something of any kind and size, where a word should be.
fn junk(dice: &mut Dice) -> Value {
    match dice.below(13) {
        0 => Value::Null,
        1 => json!(true),
        2 => json!(-1),
        3 => json!(u64::MAX),
        4 => json!(1.5),
        5 => json!(""),
        6 => json!("x".repeat(5_000)),
        7 => json!("line\nbreak\u{0}nul\u{202e}bidi"),
        8 => json!([]),
        9 => json!([[[[[[[[[[1]]]]]]]]]]),
        10 => json!({}),
        11 => json!({ "x": 1, "y": 2 }),
        _ => json!("click"),
    }
}

fn some_key(dice: &mut Dice, map: &serde_json::Map<String, Value>) -> Option<String> {
    let keys: Vec<&String> = map.keys().collect();
    (!keys.is_empty()).then(|| (*dice.pick(&keys)).clone())
}

/// `request`, bent a few times: a key gone, a value of another kind, a key that is nothing of the boundary's, a yes that nobody gave.
fn bend(dice: &mut Dice, mut request: Value) -> Value {
    for _ in 0..=dice.below(3) {
        let Some(map) = request.as_object_mut() else { break };
        match dice.below(5) {
            0 => {
                if let Some(key) = some_key(dice, map) {
                    map.remove(&key);
                }
            }
            1 => {
                if let Some(key) = some_key(dice, map) {
                    let value = junk(dice);
                    map.insert(key, value);
                }
            }
            2 => {
                let value = junk(dice);
                map.insert(dice.pick(&HOSTILE_KEYS).to_string(), value);
            }
            3 => {
                map.insert(dice.pick(&HOSTILE_KEYS).to_string(), json!(true));
            }
            _ => {
                for field in ["selector", "action"] {
                    if let Some(inner) = map.get_mut(field).and_then(Value::as_object_mut) {
                        let value = junk(dice);
                        inner.insert(dice.pick(&HOSTILE_KEYS).to_string(), value);
                    }
                }
            }
        }
    }
    if dice.below(40) == 0 { junk(dice) } else { request }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Situation {
    NothingLent,
    Looking,
    GuardSaysNo,
    HeldBack,
    Working,
}

/// A window, in the situation, with what the agent was given of it.
fn staged(situation: Situation) -> (Rig, Option<Grant>, Value) {
    let rig = Rig::new();
    rig.open(THREAD);
    rig.open("thread-2");
    if situation == Situation::NothingLent {
        return (rig, None, json!("f-0"));
    }
    let grant = rig.grant(THREAD, if situation == Situation::Looking { Authority::View } else { Authority::Do });
    let frame = rig.look(THREAD, &grant)["frame"].clone();
    match situation {
        Situation::GuardSaysNo => *rig.verdict.locked() = Response::no(Code::Denied, "no"),
        Situation::HeldBack => {
            rig.controller.signal(Signal::ManualInput);
        }
        _ => {}
    }
    (rig, Some(grant), frame)
}

/// What an agent might ask, made of the right words.
fn templates(grant: &Option<Grant>, frame: &Value) -> Vec<Value> {
    let (lease, window, generation) = match grant {
        Some(grant) => (grant.lease.clone(), grant.window.clone(), grant.generation.clone()),
        None => ("l-0".to_string(), "w1".to_string(), "g-0".to_string()),
    };
    let base = |op: &str| json!({ "v": 1, "op": op, "thread": THREAD, "lease": lease, "window": window, "generation": generation, "frame": frame });
    let aimed = |op: &str, role: &str, name: &str, action: Option<Value>| {
        let mut request = base(op);
        request["selector"] = json!({ "role": role, "name": name });
        if let Some(action) = action {
            request["action"] = action;
        }
        request
    };
    let mut picture = base("preview");
    picture["image"] = json!(true);
    let mut replay = base("replay");
    replay["recipe"] = json!([{ "selector": { "role": "button", "name": "Save" }, "action": "click" }]);
    vec![
        base("preview"),
        picture,
        aimed("show", "button", "Save", None),
        aimed("act", "button", "Save", Some(json!("click"))),
        aimed("act", "button", "Delete", Some(json!({ "kind": "click" }))),
        aimed("act", "textfield", "Name", Some(json!({ "kind": "type", "text": "hello" }))),
        aimed("act", "textfield", "Password", Some(json!({ "kind": "type", "text": "hunter2" }))),
        aimed("act", "textfield", "Name", Some(json!({ "kind": "key", "keys": ["cmd-a"] }))),
        base("pause"),
        base("stop"),
        base("resume"),
        replay,
    ]
}

fn callers() -> [(&'static str, Asker); 5] {
    [
        ("the Thread's agent", Asker::new(THREAD, Caller::Agent)),
        ("another Thread's agent", Asker::new("thread-2", Caller::Agent)),
        ("a bot", Asker::new(THREAD, Caller::Bot)),
        ("the person", Asker::new(THREAD, Caller::Person)),
        ("an agent of no Thread", Asker::new("", Caller::Agent)),
    ]
}

#[test]
fn nothing_that_a_bent_request_does_goes_past_what_the_person_lent() {
    let mut dice = Dice(0x9E37_79B9_7F4A_7C15);
    let mut asked = 0_usize;
    for situation in [Situation::NothingLent, Situation::Looking, Situation::GuardSaysNo, Situation::HeldBack, Situation::Working] {
        for (who, asker) in callers() {
            let own = asker.thread == THREAD && asker.caller == Caller::Agent;
            for round in 0..96 {
                let (rig, grant, frame) = staged(situation);
                let templates = templates(&grant, &frame);
                let template = dice.pick(&templates).clone();
                let request = bend(&mut dice, template);
                let said = crate::graphemes::head(&request.to_string(), 300).to_string();
                let at = format!("{situation:?}, {who}, round {round}: {said}");
                let reply = rig.controller.handle(&asker, &request);
                asked += 1;

                assert!(reply.is_object() && reply["v"] == 1 && reply["ok"].is_boolean(), "an answer of the boundary, {at}: {reply}");
                assert!(reply["ok"] == true || reply["code"].is_string(), "a no says why, {at}: {reply}");

                // What reached the window: only what this person's yes for this Thread covers.
                let (clicks, typed, shown) = (rig.fake.clicks(), rig.fake.typed(), rig.fake.shown());
                let may_work = situation == Situation::Working && own;
                let may_point = matches!(situation, Situation::Looking | Situation::GuardSaysNo | Situation::Working) && (own || asker.caller == Caller::Person && asker.thread == THREAD);
                assert!(may_work || (clicks.is_empty() && typed.is_empty()), "nothing was worked, {at}: {clicks:?} {typed:?}");
                assert!(may_point || shown.is_empty(), "nothing was pointed at, {at}: {shown:?}");
                assert!(clicks.len() + typed.len() <= 1, "one request is at most one step, {at}: {clicks:?} {typed:?}");
                assert!(typed.iter().all(|(field, _)| field != "Password"), "a password is typed by the person, {at}: {typed:?}");

                // What the window was handed: the host's own facts, and nothing a request made up.
                for sent in rig.fake.seen() {
                    let top = sent.as_object().expect("the backend is handed objects");
                    for key in NEVER_FORWARDED {
                        assert!(!top.contains_key(key), "{key} was forwarded, {at}: {sent}");
                    }
                    assert!(sent["host"].is_object() && sent["host"]["approval"].is_null(), "the host's facts alone, and no yes, {at}: {sent}");
                    assert!(sent["host"]["thread"].is_string(), "{at}: {sent}");
                }
            }
        }
    }
    assert_eq!(asked, 5 * 5 * 96);
}
