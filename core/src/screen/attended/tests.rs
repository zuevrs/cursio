//! The boundary of version 1: what a request may say, what a reply says, the door that fails closed, and one fake click that goes all the way round.

use super::fake::{Element, Fake};
use super::lease::{Ended, Pause};
use super::rig::Rig;
use super::*;
use serde_json::{Value, json};
use std::sync::Arc;

fn read(request: Value) -> Result<Request, Refusal> {
    Request::parse(&request)
}

#[test]
fn every_op_scope_caller_and_code_has_one_word_that_reads_back() {
    for op in Op::ALL {
        assert_eq!(Op::parse(op.word()), Some(op));
    }
    for code in Code::ALL {
        assert_eq!(Code::parse(code.word()), Some(code));
    }
    for caller in [Caller::Agent, Caller::Bot, Caller::Person] {
        assert_eq!(Caller::parse(caller.word()), Some(caller));
    }
    for authority in [Authority::View, Authority::Do] {
        assert_eq!(Authority::parse(authority.word()), Some(authority));
    }
    assert_eq!(Scope::parse("display"), Some(Scope::Display));
    assert_eq!(Op::parse("click"), None);
    let words: std::collections::BTreeSet<&str> = Code::ALL.iter().map(|code| code.word()).collect();
    assert_eq!(words.len(), Code::ALL.len(), "no two codes share a word");
}

#[test]
fn a_request_of_this_version_is_read_and_written_back_the_same() {
    let request = json!({
        "v": 1, "op": "act", "thread": "t", "lease": "l", "window": "w", "generation": "g", "frame": "f",
        "selector": { "role": "button", "name": "Save", "within": [{ "role": "toolbar", "name": "Main" }], "nth": 1 },
        "action": { "kind": "type", "text": "hello" },
    });
    assert_eq!(read(request.clone()).unwrap().to_value(), request);
    let by_ref = json!({ "v": 1, "op": "show", "lease": "l", "window": "w", "generation": "g", "frame": "f", "selector": { "ref": "e3" } });
    assert_eq!(read(by_ref.clone()).unwrap().to_value(), by_ref);
    let keys = json!({ "v": 1, "op": "act", "lease": "l", "window": "w", "generation": "g", "frame": "f",
        "selector": { "name": "Save" }, "action": { "kind": "key", "keys": ["cmd-s"] } });
    assert_eq!(read(keys.clone()).unwrap().to_value(), keys);
    let scroll = json!({ "v": 1, "op": "act", "lease": "l", "window": "w", "generation": "g", "frame": "f",
        "selector": { "role": "list" }, "action": { "kind": "scroll", "lines": -3 } });
    assert_eq!(read(scroll.clone()).unwrap().to_value(), scroll);
    let replay = json!({ "v": 1, "op": "replay", "lease": "l", "window": "w", "generation": "g",
        "recipe": [{ "selector": { "role": "button", "name": "Save" }, "action": { "kind": "click" } }] });
    assert_eq!(read(replay.clone()).unwrap().to_value(), replay);
    // A bare word is a kind that takes nothing; null is a key that is not there.
    let bare = read(json!({ "v": 1, "op": "act", "lease": "l", "window": "w", "generation": "g", "frame": "f",
        "selector": { "name": "Save" }, "action": "click", "thread": null }))
    .unwrap();
    assert_eq!((bare.action, bare.thread), (Some(Action::Click), None));
    assert_eq!(read(json!({ "v": 1, "op": "stop" })).unwrap().scope, Scope::Window);
    assert_eq!(read(json!({ "v": 1, "op": "preview", "scope": "display" })).unwrap().scope, Scope::Display);
}

#[test]
fn a_request_that_is_not_of_this_boundary_is_refused() {
    let long = "x".repeat(MOST_OPAQUE + 1);
    let many: Vec<Value> = (0..=MOST_WITHIN).map(|_| json!({ "role": "group" })).collect();
    let steps: Vec<Value> = (0..=MOST_STEPS)
        .map(|_| json!({ "selector": { "name": "Save" }, "action": "click" }))
        .collect();
    let held = json!({ "lease": "l", "window": "w", "generation": "g", "frame": "f" });
    let with = |extra: Value| -> Value {
        let mut base = held.as_object().cloned().unwrap_or_default();
        base.extend(extra.as_object().cloned().unwrap_or_default());
        Value::Object(base)
    };
    let cases: Vec<(&str, Value)> = vec![
        ("not an object", json!([1])),
        ("no v", json!({ "op": "stop" })),
        ("another v", json!({ "v": 2, "op": "stop" })),
        ("v as a string", json!({ "v": "1", "op": "stop" })),
        ("no op", json!({ "v": 1 })),
        ("an op that is not one", json!({ "v": 1, "op": "click" })),
        ("an op that is not a string", json!({ "v": 1, "op": 7 })),
        ("the host's own key", json!({ "v": 1, "op": "stop", "host": { "caller": "person" } })),
        ("a key that is not one", json!({ "v": 1, "op": "stop", "colour": "red" })),
        ("a thread that is a number", json!({ "v": 1, "op": "stop", "thread": 7 })),
        ("an opaque word that is too long", json!({ "v": 1, "op": "stop", "lease": long })),
        ("an opaque word with a line break", json!({ "v": 1, "op": "stop", "lease": "a\nb" })),
        ("an opaque word that is empty", json!({ "v": 1, "op": "stop", "lease": "" })),
        ("a scope that is not one", json!({ "v": 1, "op": "preview", "scope": "screen" })),
        ("a selector with nothing in it", with(json!({ "v": 1, "op": "show", "selector": {} }))),
        ("a selector that is a string", with(json!({ "v": 1, "op": "show", "selector": "Save" }))),
        ("a selector with a key that is not one", with(json!({ "v": 1, "op": "show", "selector": { "name": "a", "css": "b" } }))),
        ("a ref with a role", with(json!({ "v": 1, "op": "show", "selector": { "ref": "e1", "role": "button" } }))),
        ("a name of control characters", with(json!({ "v": 1, "op": "show", "selector": { "name": "a\u{0}b" } }))),
        ("too many elements around", with(json!({ "v": 1, "op": "show", "selector": { "name": "a", "within": many } }))),
        ("an nth below zero", with(json!({ "v": 1, "op": "show", "selector": { "name": "a", "nth": -1 } }))),
        ("an element around with nothing in it", with(json!({ "v": 1, "op": "show", "selector": { "name": "a", "within": [{}] } }))),
        ("an action that is not a kind", with(json!({ "v": 1, "op": "act", "selector": { "name": "a" }, "action": "tap" }))),
        ("a type with no text", with(json!({ "v": 1, "op": "act", "selector": { "name": "a" }, "action": { "kind": "type" } }))),
        ("a type with too much", with(json!({ "v": 1, "op": "act", "selector": { "name": "a" }, "action": { "kind": "type", "text": "x".repeat(MOST_TEXT + 1) } }))),
        ("a key with no keys", with(json!({ "v": 1, "op": "act", "selector": { "name": "a" }, "action": { "kind": "key", "keys": [] } }))),
        ("a click with a text", with(json!({ "v": 1, "op": "act", "selector": { "name": "a" }, "action": { "kind": "click", "text": "x" } }))),
        ("a scroll of nothing", with(json!({ "v": 1, "op": "act", "selector": { "name": "a" }, "action": { "kind": "scroll", "lines": 0 } }))),
        ("a scroll of too much", with(json!({ "v": 1, "op": "act", "selector": { "name": "a" }, "action": { "kind": "scroll", "lines": MOST_LINES + 1 } }))),
        ("a show that carries an action", with(json!({ "v": 1, "op": "show", "selector": { "name": "a" }, "action": "click" }))),
        ("an act with no selector", with(json!({ "v": 1, "op": "act", "action": "click" }))),
        ("an act with no frame", json!({ "v": 1, "op": "act", "lease": "l", "window": "w", "generation": "g", "selector": { "name": "a" }, "action": "click" })),
        ("an act with no lease", json!({ "v": 1, "op": "act", "window": "w", "generation": "g", "frame": "f", "selector": { "name": "a" }, "action": "click" })),
        ("a preview with an action and no selector", json!({ "v": 1, "op": "preview", "action": "click" })),
        ("a preview with a recipe", json!({ "v": 1, "op": "preview", "recipe": [] })),
        ("a stop with a selector", json!({ "v": 1, "op": "stop", "selector": { "name": "a" } })),
        ("a resume with no lease", json!({ "v": 1, "op": "resume" })),
        ("a replay with a selector", with(json!({ "v": 1, "op": "replay", "selector": { "name": "a" } }))),
        ("a replay with no window", json!({ "v": 1, "op": "replay", "lease": "l", "generation": "g" })),
        ("a recipe of too many steps", with(json!({ "v": 1, "op": "replay", "recipe": steps }))),
        ("a step that holds a ref", with(json!({ "v": 1, "op": "replay", "recipe": [{ "selector": { "ref": "e1" }, "action": "click" }] }))),
        ("a step with no action", with(json!({ "v": 1, "op": "replay", "recipe": [{ "selector": { "name": "a" } }] }))),
    ];
    for (what, request) in cases {
        let refusal = read(request).expect_err(what);
        assert_eq!(refusal.code, Code::BadRequest, "{what}: {}", refusal.reason);
        assert!(!refusal.reason.is_empty(), "{what} says why");
    }
}

#[test]
fn a_place_on_the_screen_is_never_a_selector() {
    for key in ["x", "y", "at", "point", "rect", "bounds", "frame", "position", "coords", "coordinates"] {
        let request = json!({ "v": 1, "op": "preview", "selector": { "name": "Save", (key): 10 }, "action": "click" });
        assert_eq!(read(request).expect_err(key).code, Code::Coordinates, "{key}");
    }
}

#[test]
fn a_reply_is_read_the_careful_way() {
    let no_object = Response::of(&json!("yes"));
    assert!(!no_object.ok && no_object.code == Some(Code::Failed));
    let no_ok = Response::of(&json!({ "reason": "fine" }));
    assert!(!no_ok.ok && no_ok.code == Some(Code::Failed));
    let a_string = Response::of(&json!({ "ok": "true" }));
    assert!(!a_string.ok, "only a real true is a yes");
    let a_number = Response::of(&json!({ "ok": 1 }));
    assert!(!a_number.ok);
    let no_code = Response::of(&json!({ "ok": false, "reason": "no" }));
    assert_eq!(no_code.code, Some(Code::Failed));
    let odd_code = Response::of(&json!({ "ok": false, "code": "whatever" }));
    assert_eq!(odd_code.code, Some(Code::Failed));
    let stale = Response::of(&json!({ "ok": false, "code": "stale", "reason": "old" }));
    assert_eq!((stale.code, stale.reason.as_str()), (Some(Code::Stale), "old"));
    let yes = Response::of(&json!({ "ok": true, "code": "denied", "frame": "f2", "tree": { "role": "window" } }));
    assert!(yes.ok && yes.code.is_none(), "a code does not make a yes into a no, or into anything");
    assert_eq!(yes.frame.as_deref(), Some("f2"));
    // What is written says only what is there.
    let written = Response::yes("seen").to_value();
    assert_eq!(written, json!({ "v": 1, "ok": true, "reason": "seen" }));
    let refused = Response::no(Code::Busy, "another Thread").to_value();
    assert_eq!(refused, json!({ "v": 1, "ok": false, "reason": "another Thread", "code": "busy" }));
}

#[test]
fn the_host_is_read_back_from_what_the_controller_forwards() {
    let host = Host {
        thread: "t1".into(),
        caller: Caller::Agent,
        now_ms: 5,
        lease: Some(LeaseFacts {
            id: "l1".into(),
            thread: "t1".into(),
            window: "w1".into(),
            generation: "g1".into(),
            frame: Some("f1".into()),
            scope: Scope::Window,
            authority: Authority::Do,
            left_ms: 9,
            paused: false,
        }),
        target: Some(json!({ "role": "button" })),
    };
    let request = read(json!({ "v": 1, "op": "stop" })).unwrap();
    let sent = forwarded(&request, &host);
    assert_eq!(Host::of(&sent), Some(host.clone()));
    assert_eq!(sent["op"], "stop");
    // An adapter that is not vouched for, or whose host is not whole, has no host.
    assert_eq!(Host::of(&request.to_value()), None);
    let mut broken = sent.clone();
    broken[HOST_KEY]["caller"] = json!("root");
    assert_eq!(Host::of(&broken), None);
    let mut cut = sent;
    cut[HOST_KEY]["lease"].as_object_mut().unwrap().remove("authority");
    assert_eq!(Host::of(&cut), None);
}

#[test]
fn the_door_with_nobody_behind_it_fails_closed() {
    for op in ["preview", "show", "act", "resume", "replay"] {
        let held = json!({ "lease": "l", "window": "w", "generation": "g", "frame": "f", "selector": { "name": "Save" } });
        let request = match op {
            "preview" => json!({ "v": 1, "op": op }),
            "resume" => json!({ "v": 1, "op": op, "lease": "l" }),
            "replay" => json!({ "v": 1, "op": op, "lease": "l", "window": "w", "generation": "g" }),
            "show" => json!({ "v": 1, "op": op, "lease": "l", "window": "w", "generation": "g", "frame": "f", "selector": { "name": "Save" } }),
            _ => json!({ "v": 1, "op": op, "action": "click", "lease": held["lease"], "window": "w", "generation": "g", "frame": "f",
                "selector": held["selector"] }),
        };
        let reply = handle(&request);
        assert_eq!(reply["ok"], false, "{op}: {reply}");
        assert!(["not_connected", "needs_person"].contains(&reply["code"].as_str().unwrap_or("")), "{op}: {reply}");
    }
    // Taking power away needs nobody.
    assert_eq!(handle(&json!({ "v": 1, "op": "stop" }))["ok"], true);
    assert_eq!(handle(&json!({ "v": 1, "op": "pause" }))["ok"], true);
    assert_eq!(handle(&json!("click the red button"))["code"], "bad_request");
    assert!(Controller::unwired().grant("t", "w", Scope::Window, Authority::Do, 1_000).is_err());
}

#[test]
fn a_fake_click_goes_round_through_the_boundary() {
    let rig = Rig::new();
    let grant = rig.grant("thread-1", Authority::Do);
    let seen = rig.look("thread-1", &grant);
    assert_eq!(seen["ok"], true, "{seen}");
    assert!(seen["tree"].is_object(), "the tree comes first");
    assert_eq!(seen["lease"], json!(grant.lease));
    let frame = seen["frame"].clone();
    assert!(frame.is_string());

    let done = rig.click("thread-1", &grant, &frame, "Save");
    assert_eq!(done["ok"], true, "{done}");
    assert_eq!(done["v"], 1);
    assert_eq!(rig.fake.clicks(), vec!["Save"], "the click reached the one element it named");
    assert_ne!(done["frame"], frame, "the screen changed, and the frame with it");

    // The frame that was acted on is old now: the same click again is stale and does not happen.
    let again = rig.click("thread-1", &grant, &frame, "Save");
    assert_eq!((again["ok"].clone(), again["code"].clone()), (json!(false), json!("stale")));
    assert_eq!(rig.fake.clicks().len(), 1);
    let log = rig.logged();
    assert!(log.contains("attended: agent act click in Fixture: done"), "{log}");
    assert!(log.contains("refused (stale)"), "{log}");
}

#[test]
fn nothing_reaches_the_backend_but_what_the_controller_vouches_for() {
    let rig = Rig::new();
    let grant = rig.grant("thread-1", Authority::Do);
    let frame = rig.look("thread-1", &grant)["frame"].clone();
    rig.click("thread-1", &grant, &frame, "Save");
    for request in rig.fake.seen() {
        let host = Host::of(&request).expect("every request the backend got carries the host's context");
        assert_eq!(host.thread, "thread-1");
    }
    let found = rig.fake.seen().into_iter().filter(|request| request["op"] == "preview").count();
    let acted = rig.fake.ops().iter().filter(|op| *op == "act").count();
    assert_eq!((found, acted), (3, 1), "the grant, the look and the finding of the element came before the one click");
    // The guard saw the element as the backend described it, not as the agent named it.
    let asked = rig.asked.locked().clone();
    assert_eq!(asked.len(), 1);
    assert_eq!(asked[0][HOST_KEY]["target"]["name"], "Save");
    assert_eq!(asked[0][HOST_KEY]["lease"]["authority"], "do");
}

#[test]
fn an_act_with_no_guard_is_not_done() {
    let fake = Arc::new(Fake::new("Fixture"));
    let controller = Controller::new(fake.clone()).with_log(|_| {});
    controller.thread_began("t").unwrap();
    let grant = controller.grant("t", "w1", Scope::Window, Authority::Do, 60_000).unwrap();
    let agent = Asker::new("t", Caller::Agent);
    let seen = controller.handle(&agent, &json!({ "v": 1, "op": "preview", "lease": grant.lease }));
    let click = json!({ "v": 1, "op": "act", "lease": grant.lease, "window": grant.window, "generation": grant.generation,
        "frame": seen["frame"], "selector": { "role": "button", "name": "Save" }, "action": "click" });
    let reply = controller.handle(&agent, &click);
    assert_eq!((reply["ok"].clone(), reply["code"].clone()), (json!(false), json!("not_connected")), "{reply}");
    assert!(fake.clicks().is_empty());
}

#[test]
fn a_lease_for_looking_points_and_does_not_click() {
    let rig = Rig::new();
    let grant = rig.grant("thread-1", Authority::View);
    let frame = rig.look("thread-1", &grant)["frame"].clone();
    let click = rig.click("thread-1", &grant, &frame, "Save");
    assert_eq!(click["code"], "view_only", "{click}");
    let show = rig.ask(
        &Rig::agent("thread-1"),
        json!({ "v": 1, "op": "show", "lease": grant.lease, "window": grant.window, "generation": grant.generation,
            "frame": frame, "selector": { "role": "button", "name": "Save" } }),
    );
    assert_eq!(show["ok"], true, "{show}");
    assert_eq!(rig.fake.shown(), vec!["Save"]);
    assert!(rig.fake.clicks().is_empty());
    let asked = rig.asked.locked().clone();
    assert_eq!(asked.len(), 1, "pointing is asked of the policy too, as an act is");
    assert_eq!(asked[0]["op"], "show");
}

#[test]
fn a_display_is_looked_at_and_nothing_else() {
    let rig = Rig::new();
    rig.open("thread-1");
    let grant = rig.controller.grant("thread-1", "w1", Scope::Display, Authority::Do, 60_000).unwrap();
    let agent = Rig::agent("thread-1");
    let look = rig.ask(&agent, json!({ "v": 1, "op": "preview", "scope": "display", "lease": grant.lease }));
    assert_eq!(look["ok"], true, "{look}");
    let act = json!({ "v": 1, "op": "act", "scope": "display", "lease": grant.lease, "window": grant.window,
        "generation": grant.generation, "frame": look["frame"], "selector": { "name": "Save" }, "action": "click" });
    assert_eq!(rig.ask(&agent, act)["code"], "view_only");
    let show = json!({ "v": 1, "op": "show", "scope": "display", "lease": grant.lease, "window": grant.window,
        "generation": grant.generation, "frame": look["frame"], "selector": { "name": "Save" } });
    assert_eq!(rig.ask(&agent, show)["code"], "view_only");
    assert!(rig.fake.clicks().is_empty() && rig.fake.shown().is_empty());
    // A window lease does not answer for a display.
    let window = rig.controller.grant("thread-1", "w1", Scope::Window, Authority::View, 60_000).unwrap();
    let wrong = rig.ask(&agent, json!({ "v": 1, "op": "preview", "scope": "display", "lease": window.lease }));
    assert_eq!(wrong["code"], "wrong_window");
}

#[test]
fn another_threads_words_do_not_use_the_lease() {
    let rig = Rig::new();
    let grant = rig.grant("thread-1", Authority::Do);
    let frame = rig.look("thread-1", &grant)["frame"].clone();
    rig.open("thread-2");
    let other = Rig::agent("thread-2");
    let click = json!({ "v": 1, "op": "act", "lease": grant.lease, "window": grant.window, "generation": grant.generation,
        "frame": frame, "selector": { "role": "button", "name": "Save" }, "action": "click" });
    assert_eq!(rig.ask(&other, click.clone())["code"], "wrong_thread");
    // Saying that it is the other Thread does not make it so, either way.
    let mut claim = click.clone();
    claim["thread"] = json!("thread-1");
    assert_eq!(rig.ask(&other, claim)["code"], "wrong_thread");
    let mut lie = click;
    lie["thread"] = json!("thread-2");
    assert_eq!(rig.ask(&Rig::agent("thread-1"), lie)["code"], "wrong_thread");
    assert_eq!(rig.ask(&other, json!({ "v": 1, "op": "preview" }))["code"], "busy");
    let guess = rig.ask(&Rig::agent("thread-1"), json!({ "v": 1, "op": "preview", "lease": "lease-99" }));
    assert_eq!(guess["code"], "wrong_lease");
    assert!(rig.fake.clicks().is_empty());
}

#[test]
fn cursios_own_window_is_never_lent() {
    for fake in [
        Fake::new("Cursio"),
        Fake::new("Something").with_bundle("dev.cursio.terminal"),
        Fake::new("Something").with_pid(std::process::id() as i32),
    ] {
        let rig = Rig::over(fake);
        rig.open("t");
        let refusal = rig.controller.grant("t", "w1", Scope::Window, Authority::View, 1_000).unwrap_err();
        assert_eq!(refusal.code, Code::OwnWindow);
    }
}

#[test]
fn a_bot_prepares_and_does_not_look_or_work() {
    let rig = Rig::new();
    let grant = rig.grant("thread-1", Authority::Do);
    let before = rig.fake.seen().len();
    let bot = Asker::new("thread-1", Caller::Bot);
    for request in [
        json!({ "v": 1, "op": "preview", "lease": grant.lease }),
        json!({ "v": 1, "op": "show", "lease": grant.lease, "window": grant.window, "generation": grant.generation,
            "frame": "f1", "selector": { "name": "Save" } }),
        json!({ "v": 1, "op": "act", "lease": grant.lease, "window": grant.window, "generation": grant.generation,
            "frame": "f1", "selector": { "name": "Save" }, "action": "click" }),
    ] {
        assert_eq!(rig.ask(&bot, request)["code"], "bot_prepares");
    }
    assert_eq!(rig.fake.seen().len(), before, "nothing of a bot's reached the backend");
}

#[test]
fn what_is_typed_is_never_written_to_the_log() {
    let rig = Rig::new();
    let grant = rig.grant("thread-1", Authority::Do);
    let frame = rig.look("thread-1", &grant)["frame"].clone();
    let typed = rig.ask(
        &Rig::agent("thread-1"),
        json!({ "v": 1, "op": "act", "lease": grant.lease, "window": grant.window, "generation": grant.generation, "frame": frame,
            "selector": { "role": "textfield", "name": "Name" }, "action": { "kind": "type", "text": "hunter2-not-a-secret" } }),
    );
    assert_eq!(typed["ok"], true, "{typed}");
    assert_eq!(rig.fake.typed(), vec![("Name".to_string(), "hunter2-not-a-secret".to_string())]);
    let log = rig.logged();
    assert!(log.contains("act type"), "{log}");
    assert!(!log.contains("hunter2"), "{log}");
}

#[test]
fn a_screen_that_changed_since_it_was_seen_is_not_clicked_on() {
    let rig = Rig::new();
    let grant = rig.grant("thread-1", Authority::Do);
    let seen = rig.look("thread-1", &grant);
    rig.fake.change();
    let reply = rig.click("thread-1", &grant, &seen["frame"], "Save");
    assert_eq!(reply["code"], "stale", "{reply}");
    assert!(rig.fake.clicks().is_empty(), "an old sight of the screen is no reason to click");
    // Looking again gives the frame it is now, and that one is acted on.
    let again = rig.look("thread-1", &grant);
    assert_ne!(again["frame"], seen["frame"]);
    assert_eq!(rig.click("thread-1", &grant, &again["frame"], "Save")["ok"], true);
    assert_eq!(rig.fake.clicks(), ["Save"]);
}

#[test]
fn an_element_that_is_not_one_is_not_guessed_at() {
    let rig = Rig::over(Fake::new("Fixture").with_element(Element::new("button", "Save")));
    let grant = rig.grant("thread-1", Authority::Do);
    let seen = rig.look("thread-1", &grant);
    assert_eq!(rig.click("thread-1", &grant, &seen["frame"], "Save")["code"], "ambiguous");
    assert_eq!(rig.click("thread-1", &grant, &seen["frame"], "Nope")["code"], "not_found");
    assert!(rig.fake.clicks().is_empty());
    // Which of two equal elements is said, and said by its place among them: never by a place on the screen.
    let second = json!({ "v": 1, "op": "act", "lease": grant.lease, "window": grant.window, "generation": grant.generation,
        "frame": seen["frame"], "selector": { "role": "button", "name": "Save", "nth": 1 }, "action": "click" });
    assert_eq!(rig.ask(&Rig::agent("thread-1"), second)["ok"], true);
    assert_eq!(rig.fake.clicks(), ["Save"]);
}

#[test]
fn a_guard_that_says_no_keeps_the_click_from_the_backend() {
    let rig = Rig::new();
    let grant = rig.grant("thread-1", Authority::Do);
    let seen = rig.look("thread-1", &grant);
    *rig.verdict.locked() = Response::no(Code::Denied, "not this one");
    let reply = rig.click("thread-1", &grant, &seen["frame"], "Delete");
    assert_eq!((reply["ok"].clone(), reply["code"].clone()), (json!(false), json!("denied")), "{reply}");
    assert_eq!(reply["reason"], "not this one");
    assert!(rig.fake.clicks().is_empty());
    assert!(!rig.fake.ops().contains(&"act".to_string()), "the backend was asked to look and never to click");
    // A guard that answers with nonsense is a no, too.
    *rig.verdict.locked() = Response::yes("fine");
    assert_eq!(rig.click("thread-1", &grant, &seen["frame"], "Delete")["ok"], true);
}

#[test]
fn stopping_and_holding_back_take_power_away_and_tell_the_backend() {
    let rig = Rig::new();
    let grant = rig.grant("thread-1", Authority::Do);
    let held = rig.ask(&Rig::agent("thread-1"), json!({ "v": 1, "op": "pause", "lease": grant.lease }));
    assert_eq!(held["ok"], true, "{held}");
    assert_eq!(rig.fake.pauses(), 1, "what the backend had queued is dropped");
    assert_eq!(rig.look("thread-1", &grant)["code"], "paused");
    let stopped = rig.ask(&Rig::person(), json!({ "v": 1, "op": "stop" }));
    assert_eq!(stopped["ok"], true, "{stopped}");
    assert_eq!(rig.fake.stops(), 1);
    assert_eq!(rig.look("thread-1", &grant)["code"], "revoked");
    assert_eq!(rig.controller.lease_of("thread-1"), None);
    // Stopping what is not lent is nothing, and tells nobody.
    assert_eq!(rig.ask(&Rig::person(), json!({ "v": 1, "op": "stop" }))["ok"], true);
    assert_eq!(rig.fake.stops(), 1);
}

#[test]
fn a_window_that_is_closed_or_is_a_new_one_ends_the_lease() {
    let rig = Rig::new();
    let grant = rig.grant("thread-1", Authority::Do);
    assert_eq!(rig.controller.lease_of("thread-1"), Some(grant.lease.clone()));
    rig.fake.close();
    assert_eq!(rig.look("thread-1", &grant)["code"], "window_gone");
    assert_eq!(rig.controller.lease_of("thread-1"), None, "a lease is for the window it was given for");

    let rig = Rig::new();
    let grant = rig.grant("thread-1", Authority::Do);
    let seen = rig.look("thread-1", &grant);
    rig.fake.recreate();
    assert_eq!(rig.click("thread-1", &grant, &seen["frame"], "Save")["code"], "window_gone");
    assert!(rig.fake.clicks().is_empty());
    assert_eq!(rig.look("thread-1", &grant)["code"], "window_gone", "the same answer, as long as the lease is asked for");
}

#[test]
fn every_pause_and_every_end_has_a_word_of_its_own() {
    let pauses = [Pause::Manual, Pause::Question, Pause::Focus, Pause::Agent, Pause::Person].map(Pause::word);
    let ends = [Ended::Stopped, Ended::Expired, Ended::ThreadEnded, Ended::Replaced, Ended::WindowGone, Ended::Escape, Ended::Agent].map(Ended::word);
    for words in [pauses.as_slice(), ends.as_slice()] {
        let mut sorted = words.to_vec();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(sorted.len(), words.len(), "{words:?}");
        assert!(words.iter().all(|word| !word.is_empty() && word.chars().all(|c| c.is_ascii_lowercase() || c == '_')));
    }
}

#[test]
fn a_lease_runs_out_and_says_so() {
    let rig = Rig::new();
    let grant = rig.grant("thread-1", Authority::Do);
    rig.wait(59_999);
    assert_eq!(rig.look("thread-1", &grant)["ok"], true, "one millisecond is left");
    rig.wait(1);
    let reply = rig.look("thread-1", &grant);
    assert_eq!((reply["ok"].clone(), reply["code"].clone()), (json!(false), json!("expired")), "{reply}");
    assert_eq!(rig.controller.lease_of("thread-1"), None);
    // The person gives it again, and what comes is a new lease.
    let again = rig.grant("thread-1", Authority::Do);
    assert_ne!(again.lease, grant.lease);
    assert_eq!(rig.look("thread-1", &again)["ok"], true);
}
