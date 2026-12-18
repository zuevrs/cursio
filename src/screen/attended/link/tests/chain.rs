//! The agent's door, the controller and the Mac's adapter, one over the other: what an agent says reaches a window that only the Mac knows, as far as the person's yes
//! goes, and what the Mac says comes back as the agent reads it.

use crate::screen::attended::stand_in::the_mac;
use crate::screen::attended::{Adapter, Authority, Controller, Door, Grant, Mac, Picked, Response, Scope, Signal};
use crate::unpoisoned::Locked as _;
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};

const THREAD: &str = "thread-1";

struct Chain {
    door: Door,
    controller: Arc<Controller>,
    asked: Arc<Mutex<Vec<Value>>>,
    grant: Grant,
}

/// The person picked the Notes window, the host bound it and said yes for a minute, and an agent is at the Thread.
fn chain() -> Chain {
    let asked = Arc::new(Mutex::new(Vec::new()));
    let mac = Arc::new(Mac::new(the_mac(asked.clone())));
    mac.pick(Picked { window: "w1".to_string(), generation: "g1".to_string(), app: "Notes".to_string(), title: "Notes".to_string() });
    let guard: Arc<dyn Adapter> = Arc::new(|_: &Value| Response::yes("allowed").to_value());
    let controller = Arc::new(Controller::new(mac).with_guard(guard));
    controller.thread_began(THREAD).expect("the Thread is open");
    let grant = controller.grant(THREAD, "w1", Scope::Window, Authority::Do, 60_000).expect("the person's yes is taken");
    let door = Door::new(controller.clone());
    door.bind(THREAD, true);
    Chain { door, controller, asked, grant }
}

impl Chain {
    /// What the agent's adapter asks of the core.
    fn ask(&self, op: &str, more: Value) -> Value {
        let mut request = json!({
            "v": 1, "op": op, "thread": THREAD, "lease": self.grant.lease, "window": self.grant.window, "generation": self.grant.generation, "scope": "window",
        });
        for (key, value) in more.as_object().into_iter().flatten() {
            request[key.as_str()] = value.clone();
        }
        self.door.ask(&request)
    }

    fn ops(&self) -> Vec<String> {
        self.asked.locked().iter().filter_map(|request| request["op"].as_str().map(str::to_string)).collect()
    }
}

#[test]
fn an_agent_looks_at_and_presses_a_window_that_only_the_mac_knows() {
    let chain = chain();
    assert_eq!(chain.ops(), Vec::<String>::new(), "the first look of the grant is the person's pick: the Mac has not been asked yet");

    let seen = chain.ask("preview", json!({}));
    assert_eq!(seen["ok"], true, "{seen}");
    let tree = &seen["tree"];
    assert_eq!((tree["window"].as_str(), tree["generation"].as_str(), tree["frame"].as_str()), (Some("w1"), Some("g1"), Some("f1.0")));
    assert_eq!(tree["root"]["id"], "1");
    assert_eq!(tree["root"]["children"][0], json!({ "id": "2", "role": "AXButton", "name": "Save", "enabled": true }));

    let said = chain.ask("act", json!({ "frame": tree["frame"], "selector": { "id": "2", "role": "AXButton", "name": "Save" }, "action": { "kind": "press" } }));
    assert_eq!(said["ok"], true, "{said}");
    assert_eq!(said["evidence"]["target"]["name"], "Save");
    let pressed = chain.asked.locked().iter().rev().find(|request| request["op"] == "act").cloned().expect("the Mac was asked to press");
    let lease = chain.grant.lease.clone();
    assert_eq!(
        pressed,
        json!({
            "v": 1, "op": "act", "thread": THREAD, "lease": lease, "window": "w1", "generation": "g1", "frame": "f1.0", "scope": "window",
            "selector": { "ref": 2 }, "action": "press",
        })
    );
}

#[test]
fn what_the_agent_reads_has_no_secret_no_place_and_no_path_of_a_picture() {
    let chain = chain();
    let seen = chain.ask("preview", json!({}));
    assert_eq!(seen["ok"], true, "{seen}");
    let carried = seen.to_string();
    for never in ["hunter2", "/private/tmp", "\"at\"", "10,8", "can_press"] {
        assert!(!carried.contains(never), "{never}: {carried}");
    }
    assert_eq!(seen["tree"]["root"]["children"][1]["value"], "Ada", "an ordinary field's value is the agent's to read");
}

#[test]
fn what_the_mac_refuses_comes_back_in_a_word_the_agent_reads() {
    let chain = chain();
    let seen = chain.ask("preview", json!({}));
    let said = chain.ask("act", json!({ "frame": seen["tree"]["frame"], "selector": { "id": "3" }, "action": { "kind": "press" } }));
    assert_eq!((said["ok"].clone(), said["evidence"]["code"].clone()), (json!(false), json!("not_found")), "{said}");
    assert_eq!(said["reason"], "no such element", "the words are the Mac's");
}

#[test]
fn an_action_the_mac_has_no_word_for_never_reaches_it() {
    let chain = chain();
    let seen = chain.ask("preview", json!({}));
    let focus = chain.ask("act", json!({ "frame": seen["tree"]["frame"], "selector": { "id": "2" }, "action": { "kind": "focus" } }));
    assert_eq!((focus["ok"].clone(), focus["evidence"]["code"].clone()), (json!(false), json!("failed")), "{focus}");
    // The Mac now says whether an element is a secret, and says this one is not: typing is not left to the person,
    // and it is the Mac's own word for typing that is missing. What the Mac does not say is read as a secret
    // (`the_mac_says_whether_an_element_is_a_secret_and_what_it_does_not_say_is_read_as_one`).
    let typed = chain.ask("act", json!({ "frame": seen["tree"]["frame"], "selector": { "id": "3" }, "action": { "kind": "set_value", "value": "Bob" } }));
    assert_eq!((typed["ok"].clone(), typed["evidence"]["code"].clone()), (json!(false), json!("failed")), "{typed}");
    assert!(chain.asked.locked().iter().all(|request| request["op"] != "act"), "the Mac was asked to act: {:?}", chain.ops());
}

#[test]
fn the_persons_input_holds_the_lease_and_the_mac_is_told_to_pause_and_is_not_asked_to_act() {
    let chain = chain();
    let seen = chain.ask("preview", json!({}));
    assert!(chain.controller.signal(Signal::ManualInput));
    assert!(chain.ops().contains(&"pause".to_string()), "{:?}", chain.ops());
    let said = chain.ask("act", json!({ "frame": seen["tree"]["frame"], "selector": { "id": "2" }, "action": { "kind": "press" } }));
    assert_eq!((said["ok"].clone(), said["evidence"]["code"].clone()), (json!(false), json!("paused")), "{said}");
    assert!(chain.ops().iter().all(|op| op != "act"), "the Mac was asked to act while the person had the hands: {:?}", chain.ops());
}

#[test]
fn stopping_ends_the_lease_and_the_mac_is_told_to_let_go() {
    let chain = chain();
    assert!(chain.controller.signal(Signal::Stop));
    assert!(chain.controller.lease_of(THREAD).is_none());
    let told = chain.asked.locked().iter().rev().find(|request| request["op"] == "stop").cloned().expect("the Mac was told to stop");
    assert_eq!(told["thread"], THREAD);
    let seen = chain.ask("preview", json!({}));
    assert_eq!(seen["ok"], false, "{seen}");
}
