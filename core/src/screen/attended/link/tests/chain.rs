//! The agent's door, the controller and the Mac's adapter, one over the other: what an agent says reaches a window that only the Mac knows, as far as the person's yes
//! goes, and what the Mac says comes back as the agent reads it.

use crate::screen::attended::stand_in::{SCREEN_PICTURE, the_mac};
use crate::screen::attended::{Adapter, Authority, Controller, Door, Grant, Mac, Picked, Response, Scope, Signal};
use crate::unpoisoned::Locked as _;
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};

const THREAD: &str = "thread-1";
const AGENT: &str = "agent-1";
const PLAIN: &str = "[1] AXWindow \"Notes\" enabled\n  [2] AXButton \"Save\" enabled at 10,8 60x24\n";

struct Chain {
    door: Door,
    controller: Arc<Controller>,
    asked: Arc<Mutex<Vec<Value>>>,
    grant: Grant,
    scope: Scope,
    mac: Arc<Mac>,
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

/// A window is lent with no agent seated, as the host that does not seat one lends it; a screen is lent with its agent seated.
fn chain_of(picked: Picked, scope: Scope, authority: Authority) -> Chain {
    let asked = Arc::new(Mutex::new(Vec::new()));
    let mac = Mac::new(the_mac(asked.clone()));
    chain_over(mac, asked, picked, scope, authority, scope == Scope::Display)
}

/// The person looks at a screen through a Mac that is made to say something else of what it saw: `change` is given what was asked and the stand-in's reply to it.
fn screen_chain_that(change: impl Fn(&Value, Value) -> Value + Send + Sync + 'static) -> Chain {
    let asked = Arc::new(Mutex::new(Vec::new()));
    let said = the_mac(asked.clone());
    let mac = Mac::new(move |request: &Value| change(request, said(request)));
    let screen = Picked { window: "d1.1".to_string(), generation: "c1.0000".to_string(), app: "Screen 1".to_string(), title: "1440 x 900 points".to_string() };
    chain_over(mac, asked, screen, Scope::Display, Authority::View, true)
}

/// The person picked the Notes window and said yes for a minute, and the Mac is made to say what `change` makes of what the stand-in says (given what was asked and the
/// stand-in's reply to it). The host seated the agent that is at the Thread if `seated`.
fn window_chain_that(seated: bool, change: impl Fn(&Value, Value) -> Value + Send + Sync + 'static) -> Chain {
    let asked = Arc::new(Mutex::new(Vec::new()));
    let said = the_mac(asked.clone());
    let mac = Mac::new(move |request: &Value| change(request, said(request)));
    let notes = Picked { window: "w1".to_string(), generation: "g1".to_string(), app: "Notes".to_string(), title: "Notes".to_string() };
    chain_over(mac, asked, notes, Scope::Window, Authority::Do, seated)
}

/// The window as a source that gives bytes says it: the look of a window that has nothing protected in it, and, to a look that asked for a picture, the picture of it as bytes with a
/// size (and the file that a careless one keeps beside it), and the word that nothing protected was in view.
fn gives_bytes(request: &Value, mut reply: Value) -> Value {
    if request["op"] == "preview" {
        reply["tree"] = json!(PLAIN);
        if request.get("image").is_some() {
            reply["evidence"]["image"] = json!({ "mime": "image/png", "width": 2, "height": 1, "data": SCREEN_PICTURE, "path": "/private/tmp/pictures/p1.png" });
            reply["evidence"]["masked"] = json!(true);
        }
    }
    reply
}

fn chain_over(mac: Mac, asked: Arc<Mutex<Vec<Value>>>, picked: Picked, scope: Scope, authority: Authority, seated: bool) -> Chain {
    let mac = Arc::new(mac);
    let window = picked.window.clone();
    mac.pick(picked);
    if seated {
        // The host seats the agent that is at the Thread with the pick.
        mac.seat(THREAD, AGENT);
    }
    let guard: Arc<dyn Adapter> = Arc::new(|_: &Value| Response::yes("allowed").to_value());
    let controller = Arc::new(Controller::new(mac.clone()).with_guard(guard));
    controller.thread_began(THREAD).expect("the Thread is open");
    let grant = controller.grant(THREAD, &window, scope, authority, 60_000).expect("the person's yes is taken");
    let door = Door::new(controller.clone());
    door.bind(THREAD, true);
    Chain { door, controller, asked, grant, scope, mac }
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

/// Takes a word out of what a Mac says of what it saw.
fn take_out(reply: &mut Value, key: &str) {
    if let Some(evidence) = reply["evidence"].as_object_mut() {
        evidence.remove(key);
    }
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

// The host did not seat the agent that is at the Thread, so no picture is asked of the Mac: with one seated, a window is pictured (`a_window_is_pictured_...` below).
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

// MENDED to the new fact: a monitor is looked at by its name and pictured in a second ask now, and is still never worked on (the old pin was that it gave no picture).
#[test]
fn a_monitor_is_looked_at_by_name_and_pictured_in_a_second_ask_and_never_worked_on() {
    let chain = screen_chain();
    assert_eq!(chain.grant.window, "d1.1");
    assert_eq!(chain.ops(), Vec::<String>::new(), "the first look of the grant is the person's pick: the Mac has not been asked yet");
    // The look is which screen it is, and the Mac is asked for no picture with it.
    let seen = chain.ask("preview", json!({}));
    assert_eq!(seen["ok"], true, "{seen}");
    assert_eq!(seen["tree"]["root"], json!({ "id": "root", "role": "display", "name": "Screen 1" }), "{seen}");
    let frame = seen["tree"]["frame"].clone();
    assert_eq!(frame, "f1.1");
    assert!(seen["evidence"].get("image").is_none(), "a look is not a picture: {seen}");
    assert!(chain.asked.locked().iter().all(|request| request.get("image").is_none()), "{:?}", chain.asked.locked());
    assert_eq!(chain.controller.stats(THREAD).images, 0);
    // The picture is a second ask for that frame, to the bound the agent names, and it is given as its bytes and a size.
    let bound = json!({ "max_side": 768, "max_bytes": 262_144 });
    let pictured = chain.ask("preview", json!({ "frame": frame, "image": bound }));
    assert_eq!(pictured["ok"], true, "{pictured}");
    assert_eq!(pictured["evidence"]["image"], json!({ "mime": "image/png", "width": 2, "height": 1, "data": SCREEN_PICTURE }), "{pictured}");
    let asked = chain.asked.locked().last().cloned().expect("the Mac was asked for the picture");
    assert_eq!((asked["image"].clone(), asked["frame"].clone(), asked["scope"].clone()), (bound, frame.clone(), json!("display")));
    assert_eq!(asked["recipient"], AGENT, "the Mac is told which agent the screen is looked at for, by the host");
    assert!(asked.get("selector").is_none() && asked.get("action").is_none(), "{asked}");
    assert_eq!(chain.controller.stats(THREAD).images, 1);
    for said in [&seen, &pictured] {
        let carried = said.to_string();
        for never in ["/private/tmp", ".png", "\"path\"", "\"at\"", "\"scale\"", "agreed"] {
            assert!(!carried.contains(never), "{never}: {carried}");
        }
    }
    // Nothing is shown, pressed or typed on it, whatever the word, and the Mac is not asked.
    let asks_before = chain.ops().len();
    for (op, more) in [
        ("show", json!({ "frame": frame, "selector": { "id": "root" } })),
        ("act", json!({ "frame": frame, "selector": { "id": "root" }, "action": { "kind": "press" } })),
        ("act", json!({ "frame": frame, "selector": { "id": "root" }, "action": { "kind": "set_value", "value": "x" } })),
    ] {
        let said = chain.ask(op, more);
        assert_eq!((said["ok"].clone(), code(&said)), (json!(false), "view_only"), "{op}: {said}");
    }
    assert_eq!(chain.ask("replay", json!({}))["ok"], false);
    assert_eq!(chain.ops().len(), asks_before, "the Mac was asked something of a monitor, and would have pressed it: {:?}", chain.ops());
}

#[test]
fn a_picture_of_a_monitor_that_the_mac_does_not_vouch_for_is_not_given_not_counted_and_not_carried() {
    // Each of these is a Mac that gives the picture and leaves out, or turns round, a word that the person's yes and the password rule rest on.
    let spoils: [(&str, fn(&mut Value)); 4] = [
        ("no word that nothing was typed", |reply| take_out(reply, "masked")),
        ("no word that the person agreed", |reply| take_out(reply, "agreed")),
        ("the person did not agree", |reply| reply["evidence"]["agreed"] = json!(false)),
        ("a path and no bytes", |reply| reply["evidence"]["image"] = json!({ "available": true, "path": "/private/tmp/pictures/screen.png", "width": 2, "height": 1 })),
    ];
    for (name, spoil) in spoils {
        let chain = screen_chain_that(move |request: &Value, mut reply: Value| {
            if request.get("image").is_some() {
                spoil(&mut reply);
            }
            reply
        });
        let seen = chain.ask("preview", json!({}));
        assert_eq!(seen["ok"], true, "{name}: {seen}");
        for _ in 0..3 {
            let said = chain.ask("preview", json!({ "frame": seen["tree"]["frame"], "image": { "max_side": 768, "max_bytes": 262_144 } }));
            assert_eq!((said["ok"].clone(), code(&said)), (json!(false), "failed"), "{name}: {said}");
            assert!(said["evidence"].get("image").is_none(), "{name}: {said}");
            let carried = said.to_string();
            for never in [SCREEN_PICTURE, "/private/tmp", ".png", "\"path\""] {
                assert!(!carried.contains(never), "{name}: {never}: {carried}");
            }
        }
        // What was not given is not counted against the screen, the yes or the few pictures, and the lease goes on.
        assert_eq!(chain.controller.stats(THREAD).images, 0, "{name}");
        assert!(chain.controller.lease_of(THREAD).is_some(), "{name}");
    }
}

#[test]
fn a_monitor_that_is_gone_or_set_up_otherwise_ends_the_lease_and_the_mac_is_asked_nothing_more() {
    for word in ["off_screen", "display_changed"] {
        let chain = screen_chain_that(move |request: &Value, reply: Value| {
            if request.get("image").is_some() {
                return json!({ "ok": false, "reason": "the screens are set up otherwise now", "evidence": { "code": word, "state": "running" } });
            }
            reply
        });
        let seen = chain.ask("preview", json!({}));
        let gone = chain.ask("preview", json!({ "frame": seen["tree"]["frame"], "image": {} }));
        assert_eq!((gone["ok"].clone(), code(&gone)), (json!(false), "window_gone"), "{word}: {gone}");
        assert!(chain.controller.lease_of(THREAD).is_none(), "{word}: the yes was to the screen as it was");
        let asked = chain.ops().len();
        let again = chain.ask("preview", json!({}));
        assert_eq!(again["ok"], false, "{word}: {again}");
        assert!(again.get("tree").is_none() && again["evidence"].get("image").is_none(), "{word}: {again}");
        assert_eq!(chain.ops().len(), asked, "{word}: the Mac was asked for a screen that is not lent any more");
    }
}

#[test]
fn a_monitor_that_has_no_yes_yet_is_refused_in_the_macs_words_and_kept_lent_and_a_typing_person_is_not_pictured() {
    for (word, expected) in [("needs_approval", "needs_approval"), ("secret_in_view", "protected")] {
        let chain = screen_chain_that(move |request: &Value, reply: Value| {
            if request.get("image").is_some() {
                return json!({ "ok": false, "reason": "in the Mac's words", "evidence": { "code": word, "state": "running" } });
            }
            reply
        });
        let seen = chain.ask("preview", json!({}));
        let said = chain.ask("preview", json!({ "frame": seen["tree"]["frame"], "image": {} }));
        assert_eq!((said["ok"].clone(), code(&said)), (json!(false), expected), "{word}: {said}");
        assert_eq!(said["reason"], "in the Mac's words");
        assert!(said["evidence"].get("image").is_none(), "{word}: {said}");
        assert_eq!(chain.controller.stats(THREAD).images, 0);
        assert!(chain.controller.lease_of(THREAD).is_some(), "{word}: a refusal that can pass does not take the lease away");
    }
}

#[test]
fn a_picture_of_a_monitor_follows_the_frame_the_hands_and_the_lease_and_the_mac_is_asked_for_none_when_they_are_gone() {
    let chain = screen_chain();
    let seen = chain.ask("preview", json!({}));
    let frame = seen["tree"]["frame"].clone();
    let before = chain.ops().len();
    // A frame that was never given is refused by the core, before anything is asked of the Mac.
    let unseen = chain.ask("preview", json!({ "frame": "f9.9", "image": {} }));
    assert_eq!((unseen["ok"].clone(), code(&unseen)), (json!(false), "stale"), "{unseen}");
    assert_eq!(chain.ops().len(), before, "{:?}", chain.ops());
    // The person has the hands: nothing is asked of the Mac and nothing is given. Then the lease is taken away: the same.
    assert!(chain.controller.signal(Signal::ManualInput));
    let after_pause = chain.ops().len();
    let held = chain.ask("preview", json!({ "frame": frame, "image": {} }));
    assert_eq!((held["ok"].clone(), code(&held)), (json!(false), "paused"), "{held}");
    assert!(chain.controller.signal(Signal::Stop));
    let gone = chain.ask("preview", json!({ "frame": frame, "image": {} }));
    assert_eq!(gone["ok"], false, "{gone}");
    assert!(gone.get("tree").is_none() && gone["evidence"].get("image").is_none(), "{gone}");
    let pictures = chain.asked.locked().iter().filter(|request| request.get("image").is_some()).count();
    assert_eq!(pictures, 0, "the Mac was asked for a picture while the frame was not the last, the hands were on the screen or the lease was gone: {:?}", chain.ops());
    assert!(chain.ops().len() >= after_pause);
    assert_eq!(chain.controller.stats(THREAD).images, 0);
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

#[test]
fn a_window_is_pictured_in_a_second_ask_as_bytes_and_a_size_and_counted_once() {
    let chain = window_chain_that(true, gives_bytes);
    let seen = seen_by_the_mac(&chain);
    assert!(seen["evidence"].get("image").is_none(), "a look is not a picture: {seen}");
    let frame = seen["tree"]["frame"].clone();
    // The picture is a second ask for that frame, to the bound the agent names, and it is given as its bytes and a size, with the tree.
    let bound = json!({ "max_side": 512, "max_bytes": 100_000 });
    let pictured = chain.ask("preview", json!({ "frame": frame, "image": bound }));
    assert_eq!(pictured["ok"], true, "{pictured}");
    assert_eq!(pictured["evidence"]["image"], json!({ "mime": "image/png", "width": 2, "height": 1, "data": SCREEN_PICTURE }), "{pictured}");
    assert_eq!(pictured["tree"]["frame"], frame, "{pictured}");
    let lease = chain.grant.lease.clone();
    assert_eq!(
        chain.asked.locked().last().cloned(),
        Some(json!({
            "v": 1, "op": "preview", "thread": THREAD, "lease": lease, "window": "w1", "generation": "g1", "frame": "f1.0", "scope": "window", "image": bound,
        })),
        "the Mac is asked for the window that was lent, in the generation it was lent in, the frame that was read and the bound that was named, and nothing else"
    );
    assert_eq!(chain.controller.stats(THREAD).images, 1);
    let carried = pictured.to_string();
    for never in ["/private/tmp", ".png", "\"path\"", "\"available\"", "hunter2"] {
        assert!(!carried.contains(never), "{never}: {carried}");
    }
    // A frame is pictured once: asking again is refused by the core, and the Mac is not asked.
    let asked = chain.asked.locked().len();
    let again = chain.ask("preview", json!({ "frame": frame, "image": bound }));
    assert_eq!(again["ok"], false, "{again}");
    assert!(again["evidence"].get("image").is_none(), "{again}");
    assert_eq!(chain.asked.locked().len(), asked, "the Mac was asked for a frame that was pictured");
    assert_eq!(chain.controller.stats(THREAD).images, 1);
}

#[test]
fn a_window_is_not_pictured_for_an_agent_that_the_host_did_not_seat_and_not_after_the_host_lets_go() {
    let chain = window_chain_that(false, gives_bytes);
    let seen = seen_by_the_mac(&chain);
    let ask = json!({ "frame": seen["tree"]["frame"], "image": { "max_side": 512, "max_bytes": 100_000 } });
    let before = chain.ops().len();
    let refused = chain.ask("preview", ask.clone());
    assert_eq!((refused["ok"].clone(), code(&refused)), (json!(false), "failed"), "{refused}");
    assert_eq!(chain.ops().len(), before, "the Mac was asked, and would have captured the window for an agent that nobody named");
    assert_eq!(chain.controller.stats(THREAD).images, 0);
    // The host seats the agent and lets go again: nobody is seated, and the Mac is not asked.
    chain.mac.seat(THREAD, AGENT);
    chain.mac.forget();
    let gone = chain.ask("preview", ask.clone());
    assert_eq!((gone["ok"].clone(), code(&gone)), (json!(false), "failed"), "{gone}");
    assert_eq!(chain.ops().len(), before, "the Mac was asked for a window that nobody is seated at");
    // The host seats the agent: the same ask is given, and the refusals before did not count against the window.
    chain.mac.seat(THREAD, AGENT);
    assert_eq!(chain.ask("preview", ask)["ok"], true);
    assert_eq!(chain.controller.stats(THREAD).images, 1);
}

#[test]
fn a_picture_of_another_window_or_generation_than_the_one_lent_ends_the_lease_and_none_of_it_is_given() {
    for (name, key, other) in [("another window", "window", "w2"), ("another generation", "generation", "g2"), ("a screen", "window", "d1.1")] {
        let chain = window_chain_that(true, move |request: &Value, reply: Value| {
            let mut reply = gives_bytes(request, reply);
            if request.get("image").is_some() {
                reply["evidence"][key] = json!(other);
            }
            reply
        });
        let seen = seen_by_the_mac(&chain);
        let said = chain.ask("preview", json!({ "frame": seen["tree"]["frame"], "image": { "max_side": 512, "max_bytes": 100_000 } }));
        assert_eq!((said["ok"].clone(), code(&said)), (json!(false), "window_gone"), "{name}: {said}");
        assert!(said.get("tree").is_none() && said["evidence"].get("image").is_none(), "{name}: {said}");
        assert!(!said.to_string().contains(SCREEN_PICTURE), "{name}: {said}");
        assert!(chain.controller.lease_of(THREAD).is_none(), "{name}: the yes was to the window that was lent");
        assert_eq!(chain.controller.stats(THREAD).images, 0, "{name}");
        let asked = chain.ops().len();
        assert_eq!(chain.ask("preview", json!({}))["ok"], false, "{name}");
        assert_eq!(chain.ops().len(), asked, "{name}: the Mac was asked for a window that is not lent any more");
    }
}

#[test]
fn a_picture_of_another_frame_is_stale_and_one_that_the_mac_does_not_vouch_for_is_not_given_or_counted() {
    // Each of these is a Mac that gives the picture and turns round a word that the lease or the password rule rests on, or gives it as the file it makes today.
    let spoils: [(&str, &str, fn(&mut Value)); 5] = [
        ("another frame", "stale", |reply| reply["evidence"]["frame"] = json!("f9.9")),
        ("no word that nothing protected was in view", "failed", |reply| take_out(reply, "masked")),
        ("the person did not agree", "failed", |reply| reply["evidence"]["agreed"] = json!(false)),
        ("a path and no bytes", "failed", |reply| reply["evidence"]["image"] = json!({ "available": true, "path": "/private/tmp/pictures/p1.png", "width": 2, "height": 1 })),
        ("a picture wider than the agent can take", "failed", |reply| reply["evidence"]["image"]["width"] = json!(513)),
    ];
    for (name, expected, spoil) in spoils {
        let chain = window_chain_that(true, move |request: &Value, reply: Value| {
            let mut reply = gives_bytes(request, reply);
            if request.get("image").is_some() {
                spoil(&mut reply);
            }
            reply
        });
        let seen = seen_by_the_mac(&chain);
        for _ in 0..3 {
            let said = chain.ask("preview", json!({ "frame": seen["tree"]["frame"], "image": { "max_side": 512, "max_bytes": 100_000 } }));
            assert_eq!((said["ok"].clone(), code(&said)), (json!(false), expected), "{name}: {said}");
            assert!(said["evidence"].get("image").is_none(), "{name}: {said}");
            let carried = said.to_string();
            for never in [SCREEN_PICTURE, "/private/tmp", ".png", "\"path\""] {
                assert!(!carried.contains(never), "{name}: {never}: {carried}");
            }
        }
        // What was not given is not counted against the window or the few pictures, and the lease goes on with its tree.
        assert_eq!(chain.controller.stats(THREAD).images, 0, "{name}");
        assert!(chain.controller.lease_of(THREAD).is_some(), "{name}");
        assert_eq!(chain.ask("preview", json!({}))["ok"], true, "{name}");
    }
}

#[test]
fn a_mac_whose_window_source_gives_only_a_file_or_does_not_understand_the_ask_gives_no_picture_and_no_path() {
    // The stand-in as the window source is today: it keeps the picture in a file and names it, and the link does not take a path for a picture.
    let chain = window_chain_that(true, |_: &Value, reply: Value| reply);
    let seen = seen_by_the_mac(&chain);
    let said = chain.ask("preview", json!({ "frame": seen["tree"]["frame"], "image": { "max_side": 512, "max_bytes": 100_000 } }));
    assert_eq!((said["ok"].clone(), code(&said)), (json!(false), "failed"), "{said}");
    let carried = said.to_string();
    for never in ["/private/tmp", ".png", "\"path\"", "\"available\""] {
        assert!(!carried.contains(never), "{never}: {carried}");
    }
    assert_eq!(chain.controller.stats(THREAD).images, 0);
    // A source that refuses the ask for bytes before it captures anything is told as it is, and the lease goes on.
    let chain = window_chain_that(true, |request: &Value, reply: Value| {
        if request.get("image").is_some() {
            return json!({ "ok": false, "reason": "`image` is true or false", "evidence": { "code": "bad_request", "state": "running" } });
        }
        reply
    });
    let seen = seen_by_the_mac(&chain);
    let said = chain.ask("preview", json!({ "frame": seen["tree"]["frame"], "image": { "max_side": 512, "max_bytes": 100_000 } }));
    assert_eq!((said["ok"].clone(), code(&said)), (json!(false), "failed"), "{said}");
    assert!(said["reason"].as_str().is_some_and(|words| words.contains("bytes")), "{said}");
    assert!(chain.controller.lease_of(THREAD).is_some());
}
