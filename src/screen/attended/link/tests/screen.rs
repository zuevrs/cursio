//! The Mac's link for a screen, one call at a time: what is asked of the Mac for a look at a screen and for a picture of it, and what of the Mac's answer goes on. A
//! screen is looked at and nothing else is done to it, its look is its name, and the one picture that goes on is bytes with a size, only when the Mac says that the person
//! said yes to showing this screen to this agent and that nothing was captured while a password could be typed. The Mac here is a stand-in that says what it is told.

use crate::screen::attended::{Adapter, Authority, Caller, Host, LeaseFacts, Mac, Scope};
use crate::unpoisoned::Locked as _;
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};

const PICTURE: &str = "iVBORw0KGgo=";

/// The Mac's adapter as a stand-in: it says what it is told to say, and keeps what it was asked.
fn mac_that_says(reply: Value) -> (Mac, Arc<Mutex<Vec<Value>>>) {
    let asked = Arc::new(Mutex::new(Vec::new()));
    let mac = Mac::new({
        let asked = asked.clone();
        move |request: &Value| {
            asked.locked().push(request.clone());
            reply.clone()
        }
    });
    (mac, asked)
}

/// The same, for the agent that the host seated at the Thread of the lease: a picture is asked of the Mac for no other.
fn mac_for_the_agent_that_says(reply: Value) -> (Mac, Arc<Mutex<Vec<Value>>>) {
    let (mac, asked) = mac_that_says(reply);
    mac.seat("t1", "agent-1");
    (mac, asked)
}

/// What the Mac says of a look at a screen: which one it is and where, and a file that a careless adapter names whether a picture was asked for or not.
fn looked() -> Value {
    json!({
        "ok": true, "reason": "",
        "evidence": {
            "state": "running", "window": "d1.1", "generation": "c1.0", "frame": "f1.1", "app": "Screen 1", "title": "1440 x 900 points, scale 2",
            "display": { "at": [0, 0, 1440, 900], "scale": 2 },
            "image": { "available": true, "path": "/private/tmp/pictures/screen.png", "width": 2, "height": 1 },
        },
    })
}

/// What the Mac says when a picture was asked for, and it made one of the screen that the person said yes to.
fn pictured() -> Value {
    let mut said = looked();
    said["evidence"]["image"] = json!({ "mime": "image/png", "width": 2, "height": 1, "data": PICTURE, "path": "/private/tmp/pictures/screen.png" });
    said["evidence"]["masked"] = json!(true);
    said["evidence"]["agreed"] = json!(true);
    said
}

/// The controller's context for a lease of a screen that is looked at, and not worked on.
fn host() -> Host {
    Host {
        thread: "t1".to_string(),
        caller: Caller::Agent,
        now_ms: 5,
        lease: Some(LeaseFacts {
            id: "lease-1".to_string(),
            thread: "t1".to_string(),
            window: "d1.1".to_string(),
            generation: "c1.0".to_string(),
            frame: Some("f1.1".to_string()),
            scope: Scope::Display,
            authority: Authority::View,
            left_ms: 1_000,
            paused: false,
        }),
        target: None,
    }
}

/// A request as the controller forwards it to its backend for the lease of a screen.
fn call(op: &str, more: Value) -> Value {
    let mut request = json!({ "v": 1, "op": op, "lease": "lease-1", "window": "d1.1", "generation": "c1.0", "scope": "display" });
    for (key, value) in more.as_object().into_iter().flatten() {
        request[key.as_str()] = value.clone();
    }
    request["host"] = host().to_value();
    request
}

fn code(said: &Value) -> &str {
    said["code"].as_str().unwrap_or("none")
}

fn bound() -> Value {
    json!({ "max_side": 768, "max_bytes": 262_144 })
}

/// Takes `key` out of the object at `at` in what the Mac said.
fn take_out(said: &mut Value, at: &str, key: &str) {
    if let Some(object) = said.pointer_mut(at).and_then(Value::as_object_mut) {
        object.remove(key);
    }
}

#[test]
fn a_look_at_a_screen_is_asked_of_the_mac_without_a_picture_and_says_which_screen_it_is() {
    let (mac, asked) = mac_that_says(looked());
    let said = mac.handle(&call("preview", json!({})));
    assert_eq!(said["ok"], true, "{said}");
    assert_eq!(said["tree"], json!({ "role": "display", "name": "Screen 1" }), "a screen has no elements: its name is its tree");
    assert_eq!((said["window"].as_str(), said["generation"].as_str(), said["frame"].as_str()), (Some("d1.1"), Some("c1.0"), Some("f1.1")));
    assert_eq!(said["evidence"]["window"], json!({ "app": "Screen 1", "title": "1440 x 900 points, scale 2" }));
    let asked = asked.locked().clone();
    assert_eq!(
        asked,
        [json!({ "v": 1, "op": "preview", "thread": "t1", "lease": "lease-1", "window": "d1.1", "generation": "c1.0", "scope": "display" })],
        "no picture was asked for, and no element"
    );
    let carried = said.to_string();
    for never in ["/private/tmp", "\"path\"", "\"image\"", "\"masked\"", "\"at\"", "scale\":2"] {
        assert!(!carried.contains(never), "a look is not a picture and gives no place: {never}: {carried}");
    }
}

#[test]
fn a_picture_of_a_screen_is_asked_to_the_bound_the_agent_named_and_comes_as_its_bytes_and_nothing_else() {
    let (mac, asked) = mac_for_the_agent_that_says(pictured());
    let said = mac.handle(&call("preview", json!({ "frame": "f1.1", "image": bound() })));
    assert_eq!(said["ok"], true, "{said}");
    assert_eq!(said["evidence"]["image"], json!({ "mime": "image/png", "width": 2, "height": 1, "data": PICTURE }), "bytes with a size, and no word of a file");
    assert_eq!(said["evidence"]["masked"], true);
    assert_eq!(said["frame"], "f1.1", "the picture is of the frame that was asked for");
    let carried = said.to_string();
    for never in ["/private/tmp", "\"path\"", "\"available\"", "\"at\"", "agreed"] {
        assert!(!carried.contains(never), "{never}: {carried}");
    }
    let asked = asked.locked().clone();
    assert_eq!(asked.len(), 1, "{asked:?}");
    assert_eq!((asked[0]["image"].clone(), asked[0]["frame"].as_str(), asked[0]["scope"].as_str()), (bound(), Some("f1.1"), Some("display")));
    // MENDED to the new fact: an agent that named no bound is asked of with a small one of the link's own, and not in plain words (the Mac is always asked for bytes within a bound).
    let (mac, asked) = mac_for_the_agent_that_says(pictured());
    assert_eq!(mac.handle(&call("preview", json!({ "frame": "f1.1", "image": true })))["ok"], true);
    assert_eq!(asked.locked()[0]["image"], bound(), "the bound of a picture that the agent did not bound");
}

#[test]
fn a_look_at_a_screen_names_the_agent_that_the_host_seated_and_a_word_of_an_agent_about_it_is_not_carried() {
    let (mac, asked) = mac_that_says(looked());
    mac.handle(&call("preview", json!({})));
    mac.seat("t1", "agent-1");
    mac.handle(&call("preview", json!({})));
    mac.handle(&call("preview", json!({ "frame": "f1.1", "image": true })));
    mac.handle(&call("pause", json!({})));
    // A window is not looked at for an agent, whoever is seated.
    mac.handle(&call("preview", json!({ "scope": "window", "window": "w1" })));
    // The host lets go of the agent with the pick, and the next look names none.
    mac.forget();
    mac.handle(&call("preview", json!({})));
    let named: Vec<Option<String>> = asked.locked().iter().map(|request| request["recipient"].as_str().map(str::to_string)).collect();
    assert_eq!(
        named,
        [None, Some("agent-1".to_string()), Some("agent-1".to_string()), None, None, None],
        "only a look at a screen, and only while the host has the agent seated"
    );
    // What an agent says of who it is, in what the controller forwards, is a key that a request has not.
    let (mac, asked) = mac_that_says(looked());
    mac.seat("t1", "agent-1");
    let said = mac.handle(&call("preview", json!({ "recipient": "agent-2" })));
    assert_eq!((said["ok"].clone(), code(&said)), (json!(false), "bad_request"), "{said}");
    assert!(asked.locked().is_empty(), "the Mac was asked a request that named an agent of its own");
}

#[test]
fn a_picture_that_the_mac_does_not_vouch_for_is_a_refusal_and_not_a_look_without_one_and_none_of_it_goes_on() {
    type Spoil = fn(&mut Value);
    let spoilt: &[(&str, Spoil)] = &[
        ("the Mac does not say it hid anything", |said| take_out(said, "/evidence", "masked")),
        ("the Mac says it did not", |said| said["evidence"]["masked"] = json!(false)),
        ("the Mac says it in words", |said| said["evidence"]["masked"] = json!("true")),
        ("the person's yes is not said", |said| take_out(said, "/evidence", "agreed")),
        ("the person's yes is said to be none", |said| said["evidence"]["agreed"] = json!(false)),
        ("there is no picture", |said| take_out(said, "/evidence", "image")),
        ("the picture is nothing", |said| said["evidence"]["image"] = Value::Null),
        ("the picture is a word", |said| said["evidence"]["image"] = json!("screen.png")),
        ("the picture is a file only", |said| said["evidence"]["image"] = json!({ "available": true, "path": "/private/tmp/pictures/screen.png", "width": 2, "height": 1 })),
        ("the picture is not a PNG", |said| said["evidence"]["image"]["mime"] = json!("image/jpeg")),
        ("the picture has no kind", |said| take_out(said, "/evidence/image", "mime")),
        ("the picture has no bytes", |said| said["evidence"]["image"]["data"] = json!("")),
        ("the bytes are a path", |said| said["evidence"]["image"]["data"] = json!("/private/tmp/pictures/screen.png")),
        ("the bytes are cut short", |said| said["evidence"]["image"]["data"] = json!("iVBORw0KGgo")),
        ("the picture has no width", |said| said["evidence"]["image"]["width"] = json!(0)),
        ("the picture has no height", |said| said["evidence"]["image"]["height"] = json!(0)),
        ("the picture has a height that is not a number", |said| said["evidence"]["image"]["height"] = json!("1")),
    ];
    for (name, spoil) in spoilt {
        let mut reply = pictured();
        spoil(&mut reply);
        let (mac, asked) = mac_for_the_agent_that_says(reply);
        let said = mac.handle(&call("preview", json!({ "frame": "f1.1", "image": bound() })));
        assert_eq!((said["ok"].clone(), code(&said)), (json!(false), "failed"), "{name}: {said}");
        assert!(said["reason"].as_str().is_some_and(|words| words.contains("picture")), "{name}: the words say what was not given: {said}");
        assert_eq!(asked.locked().len(), 1, "{name}");
        let carried = said.to_string();
        for never in [PICTURE, "/private/tmp", "\"path\"", "\"image\"", "\"tree\""] {
            assert!(!carried.contains(never), "{name}: {never}: {carried}");
        }
    }
}

#[test]
fn a_picture_that_was_not_asked_for_is_not_carried_whatever_the_mac_says_with_the_look() {
    // A Mac that gives a picture, and says that the person agreed, in a look that asked for none: the look goes on and the picture does not.
    let (mac, _) = mac_that_says(pictured());
    let said = mac.handle(&call("preview", json!({})));
    assert_eq!(said["ok"], true, "{said}");
    let carried = said.to_string();
    for never in [PICTURE, "\"image\"", "\"masked\"", "\"path\""] {
        assert!(!carried.contains(never), "{never}: {carried}");
    }
}

#[test]
fn nothing_is_pointed_pressed_typed_or_replayed_on_a_screen_and_the_mac_is_not_asked() {
    let element = json!({ "ref": "1" });
    let requests = [
        ("a point", call("show", json!({ "frame": "f1.1", "selector": element }))),
        ("a press", call("act", json!({ "frame": "f1.1", "selector": element, "action": { "kind": "click" } }))),
        ("a key", call("act", json!({ "frame": "f1.1", "selector": element, "action": { "kind": "key", "keys": ["return"] } }))),
        ("a type", call("act", json!({ "frame": "f1.1", "selector": { "role": "AXTextField", "name": "Name" }, "action": { "kind": "type", "text": "x" } }))),
        ("a replay", call("replay", json!({}))),
        ("an element named in a look", call("preview", json!({ "selector": element }))),
    ];
    for (name, request) in requests {
        let (mac, asked) = mac_that_says(pictured());
        let said = mac.handle(&request);
        assert_eq!((said["ok"].clone(), code(&said)), (json!(false), "view_only"), "{name}: {said}");
        assert!(asked.locked().is_empty(), "{name}: the Mac was asked something of a screen that is only looked at");
    }
}

#[test]
fn what_stops_a_lease_of_a_screen_is_asked_of_the_mac_as_for_any_other() {
    for op in ["pause", "stop"] {
        let (mac, asked) = mac_that_says(json!({ "ok": true, "reason": "", "evidence": { "state": "idle" } }));
        let said = mac.handle(&call(op, json!({})));
        assert_eq!(said["ok"], true, "{op}: {said}");
        assert_eq!(asked.locked().len(), 1, "{op}");
    }
}

#[test]
fn a_screen_that_is_gone_or_set_up_otherwise_is_not_the_one_that_was_lent_and_the_rest_keeps_its_words() {
    let table = [
        ("off_screen", "window_gone"),
        ("display_changed", "window_gone"),
        ("needs_approval", "needs_approval"),
        ("secret_in_view", "protected"),
        ("stale_frame", "stale"),
        ("interrupted", "paused"),
        ("revoked", "revoked"),
        ("expired", "expired"),
        ("not_armed", "no_lease"),
        ("platform", "failed"),
    ];
    for (word, expected) in table {
        let (mac, _) = mac_that_says(json!({ "ok": false, "reason": "in the Mac's words", "evidence": { "code": word, "state": "paused" } }));
        let said = mac.handle(&call("preview", json!({})));
        assert_eq!((said["ok"].clone(), code(&said)), (json!(false), expected), "{word}: {said}");
        assert_eq!(said["reason"], "in the Mac's words", "the words for a person are the Mac's own");
    }
    // The same words of a window are what they were: a window that was looked at again is stale, and one that is off the screen is a thing that failed.
    let window = |word: &str| {
        let (mac, _) = mac_that_says(json!({ "ok": false, "reason": "x", "evidence": { "code": word, "state": "running" } }));
        mac.handle(&call("preview", json!({ "scope": "window", "window": "w1" })))
    };
    assert_eq!(code(&window("display_changed")), "stale");
    assert_eq!(code(&window("off_screen")), "failed");
    // What a Mac that does not take the ask for a picture of a window as bytes says to it is not said to the picture of a screen: that stays what the Mac said.
    let (mac, _) = mac_for_the_agent_that_says(json!({ "ok": false, "reason": "in the Mac's words", "evidence": { "code": "bad_request", "state": "paused" } }));
    let said = mac.handle(&call("preview", json!({ "frame": "f1.1", "image": bound() })));
    assert_eq!((said["ok"].clone(), code(&said), said["reason"].clone()), (json!(false), "bad_request", json!("in the Mac's words")), "{said}");
}
