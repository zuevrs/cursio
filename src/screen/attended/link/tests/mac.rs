use crate::screen::attended::{Adapter, Authority, Caller, Host, LeaseFacts, Mac, Picked, Scope};
use crate::unpoisoned::Locked as _;
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};

const OUTLINE: &str = "[1] AXWindow \"Notes\" enabled\n  [2] AXButton \"Save\" enabled at 10,8 60x24\n  [3] AXButton \"More\" enabled at 80,8 60x24\n";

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

/// What the Mac says of a look at a window that has a Save button and a More button.
fn looked() -> Value {
    json!({
        "ok": true, "reason": "", "tree": OUTLINE,
        "evidence": {
            "state": "running", "window": "w1", "generation": "g1", "frame": "f1.0", "app": "Notes", "title": "Notes", "elements": 3,
            "element": { "ref": 2, "role": "AXButton", "label": "Save", "enabled": true, "can_press": true, "at": [10, 8, 60, 24] },
            "image": { "available": true, "path": "/private/tmp/pictures/p1.png", "width": 800, "height": 600 },
        },
    })
}

fn done() -> Value {
    json!({ "ok": true, "reason": "", "evidence": { "state": "running" } })
}

fn host(caller: Caller, with_a_lease: bool) -> Host {
    Host {
        thread: "t1".to_string(),
        caller,
        now_ms: 5,
        lease: with_a_lease.then(|| LeaseFacts {
            id: "lease-1".to_string(),
            thread: "t1".to_string(),
            window: "w1".to_string(),
            generation: "g1".to_string(),
            frame: Some("f1.0".to_string()),
            scope: Scope::Window,
            authority: Authority::Do,
            left_ms: 1_000,
            paused: false,
        }),
        target: None,
    }
}

/// A request as the controller forwards it to its backend: its keys, and the host's context beside them.
fn call(mut request: Value, host: &Host) -> Value {
    request["host"] = host.to_value();
    request
}

fn act(selector: Value, action: Value) -> Value {
    json!({ "v": 1, "op": "act", "lease": "lease-1", "window": "w1", "generation": "g1", "frame": "f1.0", "selector": selector, "action": action })
}

fn code(said: &Value) -> &str {
    said["code"].as_str().unwrap_or("none")
}

#[test]
fn an_element_is_named_the_way_the_mac_reads_it() {
    let (mac, asked) = mac_that_says(done());
    let host = host(Caller::Agent, true);
    mac.handle(&call(act(json!({ "ref": "5" }), json!({ "kind": "click" })), &host));
    mac.handle(&call(act(json!({ "role": "AXButton", "name": "More", "nth": 1 }), json!({ "kind": "click" })), &host));
    let asked = asked.locked().clone();
    let mac_act = |selector: Value| {
        json!({
            "v": 1, "op": "act", "thread": "t1", "lease": "lease-1", "window": "w1", "generation": "g1", "frame": "f1.0", "scope": "window",
            "selector": selector, "action": "press",
        })
    };
    assert_eq!(asked, [mac_act(json!({ "ref": 5 })), mac_act(json!({ "role": "AXButton", "label": "More", "nth": 1 }))]);
}

#[test]
fn what_the_mac_cannot_do_is_refused_and_the_mac_is_not_asked() {
    let host = host(Caller::Agent, true);
    let button = json!({ "role": "AXButton", "name": "Save" });
    let requests = [
        ("a type", act(button.clone(), json!({ "kind": "type", "text": "x" })), "failed"),
        ("a key", act(button.clone(), json!({ "kind": "key", "keys": ["return"] })), "failed"),
        ("a scroll", act(button.clone(), json!({ "kind": "scroll", "lines": 3 })), "failed"),
        ("a focus", act(button.clone(), json!({ "kind": "focus" })), "failed"),
        ("what is around an element", act(json!({ "role": "AXButton", "name": "Save", "within": [{ "role": "AXToolbar" }] }), json!({ "kind": "click" })), "failed"),
        ("a role and no name", act(json!({ "role": "AXButton" }), json!({ "kind": "click" })), "failed"),
        ("a handle that is not a number", act(json!({ "ref": "e7" }), json!({ "kind": "click" })), "not_found"),
        ("a replay", json!({ "v": 1, "op": "replay", "lease": "lease-1", "window": "w1", "generation": "g1" }), "failed"),
    ];
    for (name, request, expected) in requests {
        let (mac, asked) = mac_that_says(done());
        let said = mac.handle(&call(request, &host));
        assert_eq!((said["ok"].clone(), code(&said)), (json!(false), expected), "{name}: {said}");
        assert!(asked.locked().is_empty(), "{name}: the Mac was asked");
    }
}

#[test]
fn the_lease_the_controller_holds_is_the_one_the_mac_is_told() {
    let (mac, asked) = mac_that_says(done());
    let request = json!({ "v": 1, "op": "act", "lease": "someone-elses", "window": "w9", "generation": "g9", "frame": "f1.0", "selector": { "ref": "2" }, "action": { "kind": "click" } });
    mac.handle(&call(request, &host(Caller::Agent, true)));
    let told = asked.locked()[0].clone();
    assert_eq!((told["lease"].as_str(), told["window"].as_str(), told["generation"].as_str(), told["thread"].as_str()), (Some("lease-1"), Some("w1"), Some("g1"), Some("t1")));
}

#[test]
fn a_call_with_no_context_of_the_hosts_is_refused_and_the_mac_is_not_asked() {
    let (mac, asked) = mac_that_says(done());
    let said = mac.handle(&json!({ "v": 1, "op": "preview" }));
    assert_eq!(said["ok"], false, "{said}");
    assert!(asked.locked().is_empty());
}

#[test]
fn the_first_look_of_a_grant_is_what_the_person_picked_and_the_mac_is_not_asked() {
    let (mac, asked) = mac_that_says(looked());
    let picked = Picked { window: "w1".to_string(), generation: "g1".to_string(), app: "Notes".to_string(), title: "Notes".to_string() };
    let probe = |window: &str| call(json!({ "v": 1, "op": "preview", "window": window, "scope": "window" }), &host(Caller::Person, false));

    let said = mac.handle(&probe("w1"));
    assert_eq!(said["ok"], false, "nothing was picked yet: {said}");
    assert_eq!(code(&said), "wrong_window");

    mac.pick(picked);
    let said = mac.handle(&probe("w1"));
    assert_eq!(said["ok"], true, "{said}");
    assert_eq!((said["window"].as_str(), said["generation"].as_str()), (Some("w1"), Some("g1")));
    assert_eq!(said["evidence"]["window"], json!({ "app": "Notes", "title": "Notes" }));
    assert_eq!(code(&mac.handle(&probe("w2"))), "wrong_window", "another window is not what was picked");
    assert!(asked.locked().is_empty(), "the Mac is not asked for a window that no lease holds yet");

    mac.forget();
    assert_eq!(code(&mac.handle(&probe("w1"))), "wrong_window");

    mac.pick(Picked { window: "w1".to_string(), generation: "g1".to_string(), app: "Notes".to_string(), title: "Notes".to_string() });
    mac.handle(&call(json!({ "v": 1, "op": "preview", "window": "w1" }), &host(Caller::Agent, false)));
    assert_eq!(asked.locked().len(), 1, "an agent's look is the Mac's to answer, and it answers only a lease");
}

#[test]
fn a_look_is_read_into_a_tree_and_no_place_and_no_path_of_a_picture_goes_on() {
    let (mac, _) = mac_that_says(looked());
    let said = mac.handle(&call(json!({ "v": 1, "op": "preview", "lease": "lease-1", "window": "w1", "generation": "g1" }), &host(Caller::Agent, true)));
    assert_eq!(said["ok"], true, "{said}");
    assert_eq!((said["window"].as_str(), said["generation"].as_str(), said["frame"].as_str()), (Some("w1"), Some("g1"), Some("f1.0")));
    assert_eq!(said["tree"]["ref"], "1");
    assert_eq!(said["tree"]["children"][0], json!({ "ref": "2", "role": "AXButton", "name": "Save", "enabled": true }));
    assert_eq!(said["evidence"]["window"], json!({ "app": "Notes", "title": "Notes" }));
    assert_eq!(said["evidence"]["state"], "running");
    assert_eq!(said["evidence"]["target"], json!({ "ref": "2", "role": "AXButton", "name": "Save", "enabled": true }));
    let carried = said.to_string();
    for never in ["/private/tmp", "\"at\"", "10,8", "can_press", "\"image\""] {
        assert!(!carried.contains(never), "{never}: {carried}");
    }
}

#[test]
fn the_mac_says_no_in_its_words_and_the_controller_reads_its_own() {
    let table = [
        ("bad_request", "bad_request"),
        ("version", "bad_request"),
        ("unknown_key", "bad_request"),
        ("not_armed", "no_lease"),
        ("busy", "busy"),
        ("context_mismatch", "wrong_lease"),
        ("view_only", "view_only"),
        ("scope", "view_only"),
        ("expired", "expired"),
        ("paused", "paused"),
        ("interrupted", "paused"),
        ("revoked", "revoked"),
        ("window_gone", "window_gone"),
        ("window_ambiguous", "ambiguous"),
        ("ambiguous", "ambiguous"),
        ("own_window", "own_window"),
        ("stale_frame", "stale"),
        ("needs_lookup", "stale"),
        ("display_changed", "stale"),
        ("tree_mismatch", "stale"),
        ("no_element", "not_found"),
        ("secret_field", "protected"),
        ("no_accessibility", "failed"),
        ("disabled", "failed"),
        ("occluded", "failed"),
        ("platform", "failed"),
        ("a word the Mac will have next year", "failed"),
    ];
    for (mac_code, expected) in table {
        let refusal = json!({ "ok": false, "reason": "in the Mac's words", "evidence": { "code": mac_code, "state": "paused" } });
        let (mac, _) = mac_that_says(refusal);
        let said = mac.handle(&call(act(json!({ "ref": "2" }), json!({ "kind": "click" })), &host(Caller::Agent, true)));
        assert_eq!((said["ok"].clone(), code(&said)), (json!(false), expected), "{mac_code}: {said}");
        assert_eq!(said["reason"], "in the Mac's words", "the words for a person are the Mac's own");
    }
}

#[test]
fn a_press_says_which_element_it_pressed() {
    let pressed = json!({
        "ok": true, "reason": "",
        "evidence": {
            "state": "running",
            "acted": { "action": "press", "replay": false, "element": { "ref": 5, "role": "AXButton", "label": "Save", "enabled": true, "can_press": true, "at": [1, 2, 3, 4] } },
        },
    });
    let (mac, _) = mac_that_says(pressed);
    let said = mac.handle(&call(act(json!({ "ref": "5" }), json!({ "kind": "click" })), &host(Caller::Agent, true)));
    assert_eq!(said["ok"], true, "{said}");
    assert_eq!(said["evidence"]["target"], json!({ "ref": "5", "role": "AXButton", "name": "Save", "enabled": true }));
    assert!(said.get("frame").is_none(), "what was seen before the press is not what the window shows now");
}

#[test]
fn pointing_is_said_and_the_place_to_draw_is_not() {
    let (mac, _) = mac_that_says(json!({ "ok": true, "reason": "", "evidence": { "state": "running", "highlight": { "x": 123.0, "y": 456.0, "label": "Save" } } }));
    let request = json!({ "v": 1, "op": "show", "lease": "lease-1", "window": "w1", "generation": "g1", "frame": "f1.0", "selector": { "ref": "2" } });
    let said = mac.handle(&call(request, &host(Caller::Agent, true)));
    assert_eq!(said["ok"], true, "{said}");
    assert_eq!(said["evidence"]["pointed"], true);
    let carried = said.to_string();
    assert!(!carried.contains("123") && !carried.contains("456") && !carried.contains("highlight"), "{carried}");
}

#[test]
fn pausing_and_going_on_pass_through_with_the_state_the_mac_says() {
    for (op, state) in [("pause", "paused"), ("stop", "idle"), ("resume", "running")] {
        let (mac, asked) = mac_that_says(json!({ "ok": true, "reason": "", "evidence": { "state": state } }));
        let request = json!({ "v": 1, "op": op, "lease": "lease-1" });
        let said = mac.handle(&call(request, &host(Caller::Person, true)));
        assert_eq!((said["ok"].clone(), said["evidence"]["state"].as_str()), (json!(true), Some(state)), "{op}: {said}");
        assert_eq!(asked.locked()[0]["op"], op);
        assert_eq!(asked.locked()[0]["thread"], "t1");
    }
}

#[test]
fn a_reply_that_is_not_a_reply_is_a_failure() {
    for said in [json!("yes"), json!(null), json!({ "reason": "no ok" }), json!({ "ok": "yes" })] {
        let (mac, _) = mac_that_says(said.clone());
        let reply = mac.handle(&call(json!({ "v": 1, "op": "preview", "lease": "lease-1" }), &host(Caller::Agent, true)));
        assert_eq!((reply["ok"].clone(), code(&reply)), (json!(false), "failed"), "{said}: {reply}");
    }
}

#[test]
fn the_mac_says_whether_an_element_is_a_secret_and_what_it_does_not_say_is_read_as_one() {
    let pressed = |secure: Option<bool>| {
        let mut element = json!({ "ref": 5, "role": "AXTextField", "label": "Name", "enabled": true, "can_press": true });
        if let Some(secure) = secure {
            element["secure"] = json!(secure);
        }
        let reply = json!({ "ok": true, "reason": "", "evidence": { "state": "running", "acted": { "action": "press", "replay": false, "element": element } } });
        let (mac, _) = mac_that_says(reply);
        mac.handle(&call(act(json!({ "ref": "5" }), json!({ "kind": "click" })), &host(Caller::Agent, true)))
    };
    assert_eq!(pressed(Some(false))["evidence"]["target"]["secure"], json!(false));
    assert_eq!(pressed(Some(true))["evidence"]["target"]["secure"], json!(true));

    let unsaid = pressed(None);
    assert!(unsaid["evidence"]["target"].get("secure").is_none(), "{unsaid}");
    assert!(crate::screen::attended::Target::of(&unsaid["evidence"]["target"]).secure, "an element that the Mac did not tell is one that is not worked");
}
