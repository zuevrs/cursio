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
        // A key without a reviewed grant is now denied before selector handling.
        ("a key", act(button.clone(), json!({ "kind": "key", "keys": ["return"] })), "denied"),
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

// MENDED to the new fact: a screen is looked at and pictured now (`screen.rs`); a picture of a window is still refused, and the Mac is still not asked.
#[test]
fn a_picture_of_a_window_is_refused_and_the_mac_is_not_asked_so_nothing_is_captured() {
    let host = host(Caller::Agent, true);
    let request = json!({ "v": 1, "op": "preview", "lease": "lease-1", "window": "w1", "generation": "g1", "frame": "f1.0", "image": true });
    let (mac, asked) = mac_that_says(looked());
    let said = mac.handle(&call(request, &host));
    assert_eq!((said["ok"].clone(), code(&said)), (json!(false), "failed"), "{said}");
    assert!(said["reason"].as_str().is_some_and(|words| words.contains("picture")), "the words say what is not given: {said}");
    assert!(asked.locked().is_empty(), "the Mac was asked, and would have captured the window for an answer that cannot be given");
    let carried = said.to_string();
    for never in ["/private/tmp", "\"path\"", "\"image\"", "\"tree\""] {
        assert!(!carried.contains(never), "{never}: {carried}");
    }
}

#[test]
fn a_look_that_does_not_ask_for_a_picture_is_asked_of_the_mac_without_one() {
    let (mac, asked) = mac_that_says(looked());
    let held = json!({ "v": 1, "op": "preview", "lease": "lease-1", "window": "w1", "generation": "g1", "frame": "f1.0" });
    for request in [held.clone(), json!({ "v": 1, "op": "preview", "lease": "lease-1", "window": "w1", "generation": "g1" })] {
        let said = mac.handle(&call(request, &host(Caller::Agent, true)));
        assert_eq!(said["ok"], true, "{said}");
    }
    let asked = asked.locked().clone();
    assert_eq!(asked.len(), 2);
    assert!(asked.iter().all(|request| request.get("image").is_none()), "a look that said nothing of a picture is not one that asks the Mac for it: {asked:?}");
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
fn sibling_controls_retain_individual_flags_after_renumbering() {
    let mut reply = looked();
    reply["tree"] = json!("[9] AXButton \"Save\" enabled\n[4] AXTextField enabled\n");
    reply["evidence"]["protected_refs"] = json!({"9":false, "4":true});
    let (mac, _) = mac_that_says(reply);
    let said = mac.handle(&call(json!({ "v": 1, "op": "preview", "lease": "lease-1", "window": "w1", "generation": "g1" }), &host(Caller::Agent, true)));
    assert_eq!(said["tree"]["children"][0]["secure"], false);
    assert_eq!(said["tree"]["children"][1]["secure"], true);
}

#[test]
fn preview_preserves_protection_even_for_a_secure_subrole_and_its_children() {
    for (flags, secure) in [(json!({"1":false,"2":false}), false), (json!({"1":false,"2":true}), true),
        (json!({"1":true,"2":false}), true), (json!({"1":false}), true), (json!({"1":false,"2":"false"}), true)] {
        let mut reply = looked();
        reply["evidence"]["protected_refs"] = flags;
        let (mac, _) = mac_that_says(reply);
        let said = mac.handle(&call(json!({ "v": 1, "op": "preview", "lease": "lease-1", "window": "w1", "generation": "g1" }), &host(Caller::Agent, true)));
        assert_eq!(said["tree"]["children"][0]["secure"], secure);
    }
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
        ("needs_approval", "needs_approval"),
        ("tree_mismatch", "stale"),
        ("no_element", "not_found"),
        ("secret_field", "protected"),
        ("secret_in_view", "protected"),
        ("no_accessibility", "failed"),
        ("disabled", "failed"),
        ("occluded", "occluded"),
        ("platform", "failed"),
        ("a word the Mac will have next year", "failed"),
    ];
    for (mac_code, expected) in table {
        let refusal = json!({ "ok": false, "reason": "in the Mac's words", "evidence": { "code": mac_code, "state": "paused" } });
        let (mac, _) = mac_that_says(refusal);
        let said = mac.handle(&call(act(json!({ "ref": "2" }), json!({ "kind": "click" })), &host(Caller::Agent, true)));
        assert_eq!((said["ok"].clone(), code(&said)), (json!(false), expected), "{mac_code}: {said}");
        if expected == "occluded" {
            assert!(said["reason"].as_str().is_some_and(|s| !s.trim().is_empty()));
        } else {
            assert_eq!(said["reason"], "in the Mac's words", "the words for a person are the Mac's own");
        }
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

/// A point at the Save button of a window that stands at 100,200: the Mac names the element, where it is in its window (`at`) and where its mark is on the screens (`screen`).
fn pointed_to(screen: Value, secure: Option<bool>) -> Value {
    let mut mark = json!({
        "ref": 2, "role": "AXButton", "label": "Save", "enabled": true, "can_press": true, "at": [10, 8, 60, 24], "screen": screen, "for_ms": 5000,
    });
    if let Some(secure) = secure {
        mark["secure"] = json!(secure);
    }
    json!({ "ok": true, "reason": "", "evidence": { "state": "running", "highlight": mark } })
}

fn point_at(reply: Value) -> Value {
    let (mac, asked) = mac_that_says(reply);
    let request = json!({ "v": 1, "op": "show", "lease": "lease-1", "window": "w1", "generation": "g1", "frame": "f1.0", "selector": { "ref": "2" } });
    let said = mac.handle(&call(request, &host(Caller::Agent, true)));
    assert_eq!(asked.locked().len(), 1, "one point is one question to the Mac");
    said
}

// The place of a point was not given on, and the person was not shown where the agent pointed; now it is, with the element it is of, and only so.
#[test]
fn pointing_is_said_with_the_element_and_where_its_mark_is_and_with_no_other_place() {
    let said = point_at(pointed_to(json!([110.0, 208.0, 60.0, 24.0]), Some(false)));
    assert_eq!(said["ok"], true, "{said}");
    assert_eq!(said["evidence"]["pointed"], true);
    assert_eq!(
        said["evidence"]["target"],
        json!({ "ref": "2", "role": "AXButton", "name": "Save", "enabled": true, "secure": false, "rect": { "x": 110.0, "y": 208.0, "w": 60.0, "h": 24.0 } }),
        "the place is the screen's (the window's own 100,200 and the element's 10,8 in it), not the element's place in its window"
    );
    let carried = said.to_string();
    for never in ["\"at\"", "[10", "\"screen\"", "\"highlight\"", "for_ms", "can_press"] {
        assert!(!carried.contains(never), "{never}: {carried}");
    }
}

#[test]
fn the_place_of_a_mark_is_in_points_of_the_screens_as_one_and_is_not_changed_on_its_way() {
    // The Mac gives points, whole ones, from the top left of the main screen: a screen to the left or above has a negative origin, and a screen of two pixels to a point is no
    // different from one of one. Nothing here knows a scale to multiply with or a screen to subtract from.
    for screen in [
        [-1_700.0, 140.0, 80.0, 28.0],
        [2_559.0, -1_079.0, 1.0, 1.0],
        [0.0, 0.0, 3_456.0, 2_234.0],
        [-0.0, 1_439.0, 60.0, 24.0],
    ] {
        let said = point_at(pointed_to(json!(screen), Some(false)));
        let [x, y, w, h] = screen;
        assert_eq!(said["evidence"]["target"]["rect"], json!({ "x": x, "y": y, "w": w, "h": h }), "{screen:?}: {said}");
    }
}

#[test]
fn a_place_that_cannot_be_believed_is_not_given_on_and_what_cannot_be_ringed_is_still_pointed_at() {
    let numbers = |list: &[f64]| json!(list);
    for (why, screen) in [
        ("nothing", Value::Null),
        ("not a list", json!({ "x": 1.0, "y": 2.0, "w": 3.0, "h": 4.0 })),
        ("three numbers", numbers(&[1.0, 2.0, 3.0])),
        ("five numbers", numbers(&[1.0, 2.0, 3.0, 4.0, 5.0])),
        ("words", json!(["1", "2", "3", "4"])),
        ("a hole in it", json!([1.0, null, 3.0, 4.0])),
        ("no width", numbers(&[1.0, 2.0, 0.0, 4.0])),
        ("no height", numbers(&[1.0, 2.0, 3.0, 0.0])),
        ("a width below nothing", numbers(&[1.0, 2.0, -3.0, 4.0])),
        ("a place far beyond any desk", numbers(&[1.0e12, 2.0, 3.0, 4.0])),
        ("a size far beyond any desk", numbers(&[1.0, 2.0, 3.0, 4.0e9])),
        ("a place left of any desk", numbers(&[-1.0e12, 2.0, 3.0, 4.0])),
    ] {
        let said = point_at(pointed_to(screen, Some(false)));
        assert_eq!(said["ok"], true, "{why}: the point itself was done: {said}");
        assert_eq!(said["evidence"]["pointed"], true, "{why}");
        assert!(said["evidence"]["target"].get("rect").is_none(), "{why}: {said}");
        assert_eq!(said["evidence"]["target"]["name"], "Save", "{why}: the element is still told");
    }
}

#[test]
fn the_mark_of_a_secret_or_of_an_element_that_is_not_said_to_be_plain_is_not_ringed() {
    for (why, secure) in [("a secret field", Some(true)), ("the Mac did not say", None)] {
        let said = point_at(pointed_to(json!([110.0, 208.0, 60.0, 24.0]), secure));
        assert_eq!(said["ok"], true, "{why}: {said}");
        assert!(said["evidence"]["target"].get("rect").is_none(), "{why}: {said}");
        assert!(!said.to_string().contains("208"), "{why}: no place goes on: {said}");
    }
}

#[test]
fn a_look_and_a_press_name_no_place_even_when_the_mac_gives_one() {
    // Where an element is that was looked at or pressed is never carried, whatever the Mac says of it: the controller works an element by what it is.
    let mut looked = looked();
    looked["evidence"]["element"]["screen"] = json!([110.0, 208.0, 60.0, 24.0]);
    let (mac, _) = mac_that_says(looked);
    let said = mac.handle(&call(json!({ "v": 1, "op": "preview", "lease": "lease-1", "window": "w1", "generation": "g1" }), &host(Caller::Agent, true)));
    assert!(said["evidence"]["target"].get("rect").is_none(), "{said}");

    let pressed = json!({
        "ok": true, "reason": "",
        "evidence": {
            "state": "running",
            "acted": { "action": "press", "replay": false, "element": { "ref": 5, "role": "AXButton", "label": "Save", "enabled": true, "secure": false, "screen": [110.0, 208.0, 60.0, 24.0] } },
        },
    });
    let (mac, _) = mac_that_says(pressed);
    let said = mac.handle(&call(act(json!({ "ref": "5" }), json!({ "kind": "click" })), &host(Caller::Agent, true)));
    assert_eq!(said["ok"], true, "{said}");
    assert!(said["evidence"]["target"].get("rect").is_none(), "{said}");
    assert!(!said.to_string().contains("208"), "{said}");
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

#[test]
fn a_point_must_answer_the_requested_element_before_the_host_gets_a_ring() {
    let point = || pointed_to(json!([-812.0, -56.0, 43.0, 17.0]), Some(false));
    for other in [json!(17), json!("2"), Value::Null] {
        let mut reply = point();
        reply["evidence"]["highlight"]["ref"] = other;
        let said = point_at(reply);
        assert_eq!(code(&said), "stale");
        assert!(said["evidence"].get("target").is_none());
    }
    let mut expired = point();
    expired["evidence"]["highlight"]["for_ms"] = json!(0);
    assert_eq!(code(&point_at(expired)), "stale");
    let mut both = point();
    both["evidence"]["element"] = looked()["evidence"]["element"].clone();
    assert_eq!(code(&point_at(both)), "stale");
    assert_eq!(point_at(point())["evidence"]["target"]["rect"]["x"], -812.0);
}
