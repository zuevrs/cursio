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
    scope: Scope,
}

/// The person picked the Notes window, the host bound it and said yes for a minute, and an agent is at the Thread.
fn chain() -> Chain {
    let notes = Picked { window: "w1".to_string(), generation: "g1".to_string(), app: "Notes".to_string(), title: "Notes".to_string() };
    chain_of(notes, Scope::Window, Authority::Do)
}

/// The person picked a monitor and said yes, for a minute, to be looked at: a monitor is lent to be seen and never to be worked on.
fn screen_chain() -> Chain {
    let screen = Picked { window: "d1.1".to_string(), generation: "c1.0000".to_string(), app: "Screen 1".to_string(), title: "1440 x 900 points".to_string() };
    chain_of(screen, Scope::Display, Authority::View)
}

fn chain_of(picked: Picked, scope: Scope, authority: Authority) -> Chain {
    let asked = Arc::new(Mutex::new(Vec::new()));
    let mac = Arc::new(Mac::new(the_mac(asked.clone())));
    let window = picked.window.clone();
    mac.pick(picked);
    let guard: Arc<dyn Adapter> = Arc::new(|_: &Value| Response::yes("allowed").to_value());
    let controller = Arc::new(Controller::new(mac).with_guard(guard));
    controller.thread_began(THREAD).expect("the Thread is open");
    let grant = controller.grant(THREAD, &window, scope, authority, 60_000).expect("the person's yes is taken");
    let door = Door::new(controller.clone());
    door.bind(THREAD, true);
    Chain { door, controller, asked, grant, scope }
}

impl Chain {
    /// What the agent's adapter asks of the core.
    fn ask(&self, op: &str, more: Value) -> Value {
        let mut request = json!({
            "v": 1, "op": op, "thread": THREAD, "lease": self.grant.lease, "window": self.grant.window, "generation": self.grant.generation, "scope": self.scope.word(),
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

/// What the agent is told when something is refused: the refusal's word, and no more than that.
fn code(said: &Value) -> &str {
    said["evidence"]["code"].as_str().unwrap_or_default()
}

/// How many times the Mac was asked to look.
fn looks(chain: &Chain) -> usize {
    chain.ops().iter().filter(|op| *op == "preview").count()
}

/// The tree that the Mac itself gave: the look of the grant was answered by the person's pick, and this is the first that the Mac is asked.
fn seen_by_the_mac(chain: &Chain) -> Value {
    let seen = chain.ask("preview", json!({}));
    assert_eq!(seen["ok"], true, "{seen}");
    assert_eq!(looks(chain), 1, "the Mac was asked once: {:?}", chain.ops());
    seen
}

#[test]
fn a_picture_that_an_agent_asks_for_is_refused_in_words_and_the_mac_captures_nothing() {
    let chain = chain();
    let seen = seen_by_the_mac(&chain);
    let before = looks(&chain);
    let said = chain.ask("preview", json!({ "frame": seen["tree"]["frame"], "image": {} }));
    assert_eq!((said["ok"].clone(), code(&said)), (json!(false), "failed"), "a picture asked for is given, or it is not a yes: {said}");
    assert!(said["reason"].as_str().is_some_and(|words| words.contains("picture")), "{said}");
    assert!(said.get("tree").is_none(), "{said}");
    // The Mac is not asked: asking would capture the window for an answer that cannot be given.
    assert_eq!(looks(&chain), before, "{:?}", chain.ops());
    assert!(chain.asked.locked().iter().all(|request| request.get("image").is_none()), "{:?}", chain.asked.locked());
    let carried = said.to_string();
    for never in ["/private/tmp", ".png", "\"path\"", "\"image_dropped\""] {
        assert!(!carried.contains(never), "{never}: {carried}");
    }
    assert_eq!(chain.controller.stats(THREAD).images, 0);
    // A picture refused does not take the window away: the tree is still read, and it is the Mac that reads it.
    assert_eq!(chain.ask("preview", json!({}))["ok"], true);
    assert_eq!(looks(&chain), before + 1, "{:?}", chain.ops());
    // And a picture that is not an object is not understood, whoever asks.
    assert_eq!(code(&chain.ask("preview", json!({ "frame": seen["tree"]["frame"], "image": true }))), "bad_request");
}

#[test]
fn a_picture_of_a_window_with_a_protected_field_is_not_given_and_not_asked_for() {
    let chain = chain();
    let seen = seen_by_the_mac(&chain);
    let before = looks(&chain);
    // The adapter names the elements that a picture would show, and the door does not go on.
    let masked = chain.ask("preview", json!({ "frame": seen["tree"]["frame"], "image": {}, "mask": ["3"] }));
    assert_eq!((masked["ok"].clone(), code(&masked)), (json!(false), "protected"), "{masked}");
    // The adapter that names none gets the same no from the Mac's link: a picture is not made of a window that is not understood.
    let bare = chain.ask("preview", json!({ "frame": seen["tree"]["frame"], "image": {} }));
    assert_eq!((bare["ok"].clone(), code(&bare)), (json!(false), "failed"), "{bare}");
    assert_eq!(looks(&chain), before, "the Mac was asked for a picture: {:?}", chain.ops());
    for said in [&masked, &bare] {
        assert!(!said.to_string().contains("hunter2"), "{said}");
    }
}

#[test]
fn a_picture_follows_the_generation_and_the_lease_and_the_mac_is_asked_for_none_when_they_are_gone() {
    let chain = chain();
    let seen = seen_by_the_mac(&chain);
    let frame = seen["tree"]["frame"].clone();
    let before = looks(&chain);
    // Another window's generation, and a frame that was never given: refused by the core, before anything is asked of the Mac.
    let other = chain.ask("preview", json!({ "frame": frame, "image": {}, "generation": "g0" }));
    assert_eq!((other["ok"].clone(), code(&other)), (json!(false), "stale"), "{other}");
    let unseen = chain.ask("preview", json!({ "frame": "f9.9", "image": {} }));
    assert_eq!((unseen["ok"].clone(), code(&unseen)), (json!(false), "stale"), "{unseen}");
    let other_thread = chain.door.ask(&json!({
        "v": 1, "op": "preview", "thread": "thread-2", "lease": chain.grant.lease, "window": "w1", "generation": "g1", "frame": frame, "image": {},
    }));
    assert_eq!(other_thread["ok"], false, "{other_thread}");
    assert_eq!(looks(&chain), before, "{:?}", chain.ops());
    // The person has the hands: nothing is asked of the Mac. Then the lease is taken away: nothing is asked and nothing is given.
    assert!(chain.controller.signal(Signal::ManualInput));
    let held = chain.ask("preview", json!({ "frame": frame, "image": {} }));
    assert_eq!((held["ok"].clone(), code(&held)), (json!(false), "paused"), "{held}");
    assert!(chain.controller.signal(Signal::Stop));
    let gone = chain.ask("preview", json!({ "frame": frame, "image": {} }));
    assert_eq!(gone["ok"], false, "{gone}");
    assert!(gone.get("tree").is_none(), "{gone}");
    assert_eq!(looks(&chain), before, "the Mac was asked to look at a window it was not lent: {:?}", chain.ops());
}

#[test]
fn a_monitor_is_looked_at_by_its_picture_which_is_not_given_so_it_is_refused_and_never_worked_on() {
    let chain = screen_chain();
    assert_eq!(chain.grant.window, "d1.1");
    let asks = |op: &str, more: Value| chain.ask(op, more);
    // A monitor has no tree, and its look is its picture: not given, it is not a look that was done, and it is not a silent yes.
    let seen = asks("preview", json!({}));
    assert_eq!((seen["ok"].clone(), code(&seen)), (json!(false), "failed"), "{seen}");
    assert!(seen.get("tree").is_none(), "{seen}");
    assert!(seen["reason"].as_str().is_some_and(|words| words.contains("picture")), "{seen}");
    // A picture of it, asked for in so many words, is not a way round: it needs a frame, which a monitor never has.
    let pictured = asks("preview", json!({ "frame": "f1.0", "image": {} }));
    assert_eq!((pictured["ok"].clone(), code(&pictured)), (json!(false), "stale"), "{pictured}");
    // Nothing is shown, pressed or typed on it, whatever the word.
    for (op, more) in [
        ("show", json!({ "frame": "f1.0", "selector": { "id": "2" } })),
        ("act", json!({ "frame": "f1.0", "selector": { "id": "2" }, "action": { "kind": "press" } })),
        ("act", json!({ "frame": "f1.0", "selector": { "id": "3" }, "action": { "kind": "set_value", "value": "x" } })),
    ] {
        let said = asks(op, more);
        assert_eq!((said["ok"].clone(), code(&said)), (json!(false), "view_only"), "{op}: {said}");
    }
    let replay = asks("replay", json!({}));
    assert_eq!(replay["ok"], false, "{replay}");
    assert!(chain.ops().is_empty(), "the Mac was asked something of a monitor, and would have captured it or pressed it: {:?}", chain.ops());
    assert_eq!(chain.controller.stats(THREAD).images, 0);
    for said in [&seen, &pictured] {
        let carried = said.to_string();
        for never in ["/private/tmp", ".png", "\"path\""] {
            assert!(!carried.contains(never), "{never}: {carried}");
        }
    }
}

#[test]
fn an_ordinary_look_is_the_tree_alone_and_the_mac_is_asked_for_nothing_else() {
    let chain = chain();
    for _ in 0..2 {
        let seen = chain.ask("preview", json!({}));
        assert_eq!(seen["ok"], true, "{seen}");
        assert!(seen["tree"].is_object());
        // What the agent did not ask for is not said of: no picture, and no word of one that was left.
        let evidence = seen["evidence"].as_object().cloned().unwrap_or_default();
        assert!(evidence.keys().all(|key| !key.starts_with("image")), "{seen}");
    }
    assert!(chain.asked.locked().iter().all(|request| request.get("image").is_none()), "{:?}", chain.asked.locked());
    assert_eq!(chain.controller.stats(THREAD).images, 0);
}
