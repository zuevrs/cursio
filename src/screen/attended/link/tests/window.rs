//! The Mac's link for a picture of a window, one call at a time: when the Mac is asked for one, what it is asked, and what of its answer goes on. A picture is asked of the
//! Mac only for the agent that the host seated at the Thread of the lease, in a lease of a window that is not held back, of the frame that was last given; it is asked as a
//! bound and so as bytes; and it goes on as bytes with a size and nothing else, of the window and the generation that were lent and the frame that was asked for, with the
//! Mac's word that nothing protected was in view. The Mac here is a stand-in that says what it is told.

use crate::screen::attended::{Adapter, Authority, Caller, Host, LeaseFacts, Mac, Scope};
use crate::unpoisoned::Locked as _;
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};

const OUTLINE: &str = "[1] AXWindow \"Notes\" enabled\n  [2] AXButton \"Save\" enabled at 10,8 60x24\n";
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

/// The same, for the agent that the host seated at the Thread of the lease.
fn mac_for_the_agent_that_says(reply: Value) -> (Mac, Arc<Mutex<Vec<Value>>>) {
    let (mac, asked) = mac_that_says(reply);
    mac.seat("t1", "agent-1");
    (mac, asked)
}

/// What a Mac says of a look at a window, in which a careless one names the file that it keeps a picture in whether one was asked for or not.
fn looked() -> Value {
    json!({
        "ok": true, "reason": "", "tree": OUTLINE,
        "evidence": {
            "state": "running", "window": "w1", "generation": "g1", "frame": "f1.0", "app": "Notes", "title": "Notes", "elements": 2,
            "image": { "available": true, "path": "/private/tmp/pictures/p1.png", "width": 800, "height": 600 },
        },
    })
}

/// What a Mac whose window source gives bytes says when a picture was asked for: the bytes of the window, and its word that nothing protected was in view.
fn pictured() -> Value {
    let mut said = looked();
    said["evidence"]["image"] = json!({ "mime": "image/png", "width": 2, "height": 1, "data": PICTURE, "path": "/private/tmp/pictures/p1.png" });
    said["evidence"]["masked"] = json!(true);
    said
}

/// The controller's context for a lease of a window that is worked in.
fn host() -> Host {
    Host {
        thread: "t1".to_string(),
        caller: Caller::Agent,
        now_ms: 5,
        lease: Some(LeaseFacts {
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

/// A request as the controller forwards it to its backend for the lease of a window, with `host` beside it.
fn call_with(host: &Host, op: &str, more: Value) -> Value {
    let mut request = json!({ "v": 1, "op": op, "lease": "lease-1", "window": "w1", "generation": "g1", "scope": "window" });
    for (key, value) in more.as_object().into_iter().flatten() {
        request[key.as_str()] = value.clone();
    }
    request["host"] = host.to_value();
    request
}

fn call(op: &str, more: Value) -> Value {
    call_with(&host(), op, more)
}

fn code(said: &Value) -> &str {
    said["code"].as_str().unwrap_or("none")
}

fn bound() -> Value {
    json!({ "max_side": 768, "max_bytes": 262_144 })
}

/// A picture of the frame that the lease was last given, to the bound.
fn picture_ask() -> Value {
    call("preview", json!({ "frame": "f1.0", "image": bound() }))
}

/// Takes `key` out of the object at `at` in what the Mac said.
fn take_out(said: &mut Value, at: &str, key: &str) {
    if let Some(object) = said.pointer_mut(at).and_then(Value::as_object_mut) {
        object.remove(key);
    }
}

#[test]
fn a_picture_of_a_window_is_asked_to_the_bound_the_agent_named_and_comes_as_its_bytes_and_nothing_else() {
    let (mac, asked) = mac_for_the_agent_that_says(pictured());
    let said = mac.handle(&picture_ask());
    assert_eq!(said["ok"], true, "{said}");
    assert_eq!(said["evidence"]["image"], json!({ "mime": "image/png", "width": 2, "height": 1, "data": PICTURE }), "bytes with a size, and no word of a file");
    assert_eq!(said["evidence"]["masked"], true);
    assert_eq!((said["window"].as_str(), said["generation"].as_str(), said["frame"].as_str()), (Some("w1"), Some("g1"), Some("f1.0")));
    assert_eq!(said["tree"]["role"], "AXWindow", "the tree is read with the picture, as it is with a look: {said}");
    let carried = said.to_string();
    for never in ["/private/tmp", "\"path\"", "\"available\"", "agreed"] {
        assert!(!carried.contains(never), "{never}: {carried}");
    }
    assert_eq!(
        asked.locked().clone(),
        [json!({ "v": 1, "op": "preview", "thread": "t1", "lease": "lease-1", "window": "w1", "generation": "g1", "frame": "f1.0", "scope": "window", "image": bound() })],
        "the Mac is asked as a window is looked at, with a bound; the agent is not named to it, for there is no yes of the person's of its own to compare with"
    );
    // The person's yes to a window is the lease, and not a word of the Mac's: a Mac that says nothing of one gives the picture just the same.
    assert!(pictured()["evidence"].get("agreed").is_none());
}

#[test]
fn an_agent_that_named_no_bound_is_asked_for_a_small_one_of_the_links_own_and_never_in_plain_words() {
    let (mac, asked) = mac_for_the_agent_that_says(pictured());
    let mut request = picture_ask();
    request["image"] = json!(true);
    let said = mac.handle(&request);
    assert_eq!(said["ok"], true, "{said}");
    assert_eq!(asked.locked()[0]["image"], bound(), "a Mac that is asked for a picture of a window is always asked for bytes, cut to a bound");
}

#[test]
fn a_picture_of_a_window_is_not_asked_of_the_mac_unless_it_may_be_given() {
    fn unleased(host: &mut Host) {
        host.lease = None;
    }
    fn of_a_screen(host: &mut Host) {
        host.lease.as_mut().expect("a lease").scope = Scope::Display;
    }
    fn of_another_thread(host: &mut Host) {
        host.lease.as_mut().expect("a lease").thread = "t2".to_string();
    }
    fn held_back(host: &mut Host) {
        host.lease.as_mut().expect("a lease").paused = true;
    }
    fn of_another_frame(host: &mut Host) {
        host.lease.as_mut().expect("a lease").frame = Some("f2.0".to_string());
    }
    fn of_no_frame(host: &mut Host) {
        host.lease.as_mut().expect("a lease").frame = None;
    }
    type Change = fn(&mut Host);
    let table: &[(&str, Change, &str)] = &[
        ("there is no lease", unleased, "no_lease"),
        ("the lease is of a screen", of_a_screen, "wrong_window"),
        ("the lease is of another Thread", of_another_thread, "wrong_thread"),
        ("the lease is held back", held_back, "paused"),
        ("the lease was last given another frame", of_another_frame, "stale"),
        ("the lease was given no frame", of_no_frame, "stale"),
    ];
    for (name, change, expected) in table {
        let mut host = host();
        change(&mut host);
        let (mac, asked) = mac_for_the_agent_that_says(pictured());
        let said = mac.handle(&call_with(&host, "preview", json!({ "frame": "f1.0", "image": bound() })));
        assert_eq!((said["ok"].clone(), code(&said)), (json!(false), *expected), "{name}: {said}");
        assert!(asked.locked().is_empty(), "{name}: the Mac was asked, and would have captured the window for an answer that cannot be given");
        assert!(!said.to_string().contains(PICTURE), "{name}: {said}");
    }
    // A picture is of a frame, and a request that names none is not one: the Mac is not asked.
    let (mac, asked) = mac_for_the_agent_that_says(pictured());
    let said = mac.handle(&call("preview", json!({ "image": bound() })));
    assert_eq!((said["ok"].clone(), code(&said)), (json!(false), "bad_request"), "{said}");
    assert!(asked.locked().is_empty());
    // A picture is asked with a look, and with nothing else: a point or a press that asks for one is not a request, and the Mac is not asked.
    for op in ["show", "act"] {
        let (mac, asked) = mac_for_the_agent_that_says(pictured());
        let said = mac.handle(&call(op, json!({ "frame": "f1.0", "image": bound(), "selector": { "ref": "2" }, "action": { "kind": "click" } })));
        assert_eq!((said["ok"].clone(), code(&said)), (json!(false), "bad_request"), "{op}: {said}");
        assert!(asked.locked().is_empty(), "{op}");
    }
}

#[test]
fn a_picture_of_a_window_is_for_the_agent_that_the_host_seated_at_this_thread_and_no_other() {
    // Nobody was seated: the host did not say whom the window is lent to.
    let (mac, asked) = mac_that_says(pictured());
    let said = mac.handle(&picture_ask());
    assert_eq!((said["ok"].clone(), code(&said)), (json!(false), "failed"), "{said}");
    assert!(said["reason"].as_str().is_some_and(|words| words.contains("picture") && words.contains("agent")), "{said}");
    assert!(asked.locked().is_empty());
    // Somebody was seated at another Thread: it is not the agent of this one.
    let (mac, asked) = mac_that_says(pictured());
    mac.seat("t2", "agent-2");
    assert_eq!(code(&mac.handle(&picture_ask())), "failed");
    assert!(asked.locked().is_empty());
    // The host seats the agent of this Thread, and the picture is asked for; the host lets go, and it is not asked for again.
    let (mac, asked) = mac_that_says(pictured());
    mac.seat("t1", "agent-1");
    assert_eq!(mac.handle(&picture_ask())["ok"], true);
    mac.forget();
    assert_eq!(code(&mac.handle(&picture_ask())), "failed");
    assert_eq!(asked.locked().len(), 1, "the Mac was asked for a picture of a window that nobody is seated at");
    // An agent cannot say whom a picture is for: the request has no such word, and the Mac is not asked.
    let (mac, asked) = mac_for_the_agent_that_says(pictured());
    let said = mac.handle(&call("preview", json!({ "frame": "f1.0", "image": bound(), "recipient": "agent-9" })));
    assert_eq!((said["ok"].clone(), code(&said)), (json!(false), "bad_request"), "{said}");
    assert!(asked.locked().is_empty(), "{:?}", asked.locked());
}

#[test]
fn a_picture_that_the_mac_does_not_vouch_for_is_a_refusal_and_not_a_look_without_one_and_none_of_it_goes_on() {
    let heavy = "A".repeat(4 * 100_000);
    type Spoil = Box<dyn Fn(&mut Value)>;
    let spoilt: Vec<(&str, Spoil)> = vec![
        ("the Mac does not say that nothing protected was in view", Box::new(|said| take_out(said, "/evidence", "masked"))),
        ("the Mac says it was not", Box::new(|said| said["evidence"]["masked"] = json!(false))),
        ("the Mac says it in words", Box::new(|said| said["evidence"]["masked"] = json!("true"))),
        ("the Mac says that the person did not agree", Box::new(|said| said["evidence"]["agreed"] = json!(false))),
        ("there is no picture", Box::new(|said| take_out(said, "/evidence", "image"))),
        ("the picture is nothing", Box::new(|said| said["evidence"]["image"] = Value::Null)),
        ("the picture is a word", Box::new(|said| said["evidence"]["image"] = json!("p1.png"))),
        (
            "the picture is a file only, as the Mac's window source gives it today",
            Box::new(|said| said["evidence"]["image"] = json!({ "available": true, "path": "/private/tmp/pictures/p1.png", "width": 2, "height": 1 })),
        ),
        ("the picture is not a PNG", Box::new(|said| said["evidence"]["image"]["mime"] = json!("image/jpeg"))),
        ("the picture has no kind", Box::new(|said| take_out(said, "/evidence/image", "mime"))),
        ("the picture has no bytes", Box::new(|said| said["evidence"]["image"]["data"] = json!(""))),
        ("the bytes are a path", Box::new(|said| said["evidence"]["image"]["data"] = json!("/private/tmp/pictures/p1.png"))),
        ("the bytes are cut short", Box::new(|said| said["evidence"]["image"]["data"] = json!("iVBORw0KGgo"))),
        ("the picture has no width", Box::new(|said| said["evidence"]["image"]["width"] = json!(0))),
        ("the picture has no height", Box::new(|said| said["evidence"]["image"]["height"] = json!(0))),
        ("the picture has a height that is not a number", Box::new(|said| said["evidence"]["image"]["height"] = json!("1"))),
        ("the picture is wider than the agent can take", Box::new(|said| said["evidence"]["image"]["width"] = json!(769))),
        ("the picture is taller than the agent can take", Box::new(|said| said["evidence"]["image"]["height"] = json!(769))),
        ("the picture is heavier than the agent can take", Box::new(move |said| said["evidence"]["image"]["data"] = json!(heavy.clone()))),
    ];
    for (name, spoil) in &spoilt {
        let mut reply = pictured();
        spoil(&mut reply);
        let (mac, asked) = mac_for_the_agent_that_says(reply);
        let said = mac.handle(&picture_ask());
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
fn a_picture_over_what_the_controller_gives_on_is_refused_whatever_the_agent_says_it_can_take() {
    let mut reply = pictured();
    reply["evidence"]["image"]["data"] = json!("A".repeat(4 * 400_000));
    let (mac, asked) = mac_for_the_agent_that_says(reply);
    let said = mac.handle(&call("preview", json!({ "frame": "f1.0", "image": { "max_side": 4096, "max_bytes": 100_000_000_u64 } })));
    assert_eq!((said["ok"].clone(), code(&said)), (json!(false), "failed"), "{said}");
    assert!(said["reason"].as_str().is_some_and(|words| words.contains("picture")), "{said}");
    assert_eq!(asked.locked().len(), 1);
}

#[test]
fn a_picture_is_never_taken_for_the_one_that_was_lent_another_window_or_generation_ends_the_lease_and_another_frame_is_stale() {
    type Spoil = fn(&mut Value);
    let table: &[(&str, Spoil, &str)] = &[
        ("it is of another window", |said| said["evidence"]["window"] = json!("w2"), "window_gone"),
        ("it is of another generation of the window", |said| said["evidence"]["generation"] = json!("g2"), "window_gone"),
        ("it is of a screen", |said| said["evidence"]["window"] = json!("d1.1"), "window_gone"),
        ("it does not say which window", |said| take_out(said, "/evidence", "window"), "failed"),
        ("it does not say which generation", |said| take_out(said, "/evidence", "generation"), "failed"),
        ("it is of another frame", |said| said["evidence"]["frame"] = json!("f9.9"), "stale"),
        ("it does not say which frame", |said| take_out(said, "/evidence", "frame"), "stale"),
    ];
    for (name, spoil, expected) in table {
        let mut reply = pictured();
        spoil(&mut reply);
        let (mac, asked) = mac_for_the_agent_that_says(reply);
        let said = mac.handle(&picture_ask());
        assert_eq!((said["ok"].clone(), code(&said)), (json!(false), *expected), "{name}: {said}");
        assert_eq!(asked.locked().len(), 1, "{name}");
        let carried = said.to_string();
        for never in [PICTURE, "/private/tmp", "\"image\"", "\"tree\""] {
            assert!(!carried.contains(never), "{name}: {never}: {carried}");
        }
    }
}

#[test]
fn a_mac_whose_window_source_gives_no_bytes_yet_says_so_in_words_before_it_captures_anything() {
    for word in ["bad_request", "unknown_key"] {
        let (mac, asked) = mac_for_the_agent_that_says(json!({ "ok": false, "reason": "`image` is true or false", "evidence": { "code": word, "state": "running" } }));
        let said = mac.handle(&picture_ask());
        assert_eq!((said["ok"].clone(), code(&said)), (json!(false), "failed"), "{word}: {said}");
        let words = said["reason"].as_str().unwrap_or_default();
        assert!(words.contains("window") && words.contains("bytes"), "{word}: the words are the link's own, and say what is not given: {said}");
        assert!(!words.contains("true or false"), "{word}: {said}");
        assert_eq!(asked.locked().len(), 1, "{word}");
    }
    // The same words of anything else that was asked are what they were.
    let (mac, _) = mac_for_the_agent_that_says(json!({ "ok": false, "reason": "x", "evidence": { "code": "bad_request", "state": "running" } }));
    assert_eq!(code(&mac.handle(&call("preview", json!({})))), "bad_request");
}

#[test]
fn what_the_mac_refuses_of_a_picture_of_a_window_keeps_its_words_and_its_codes() {
    let table = [
        ("secret_in_view", "protected"),
        ("stale_frame", "stale"),
        ("window_gone", "window_gone"),
        ("needs_approval", "needs_approval"),
        ("interrupted", "paused"),
        ("revoked", "revoked"),
        ("platform", "failed"),
    ];
    for (word, expected) in table {
        let (mac, asked) = mac_for_the_agent_that_says(json!({ "ok": false, "reason": "in the Mac's words", "evidence": { "code": word, "state": "running" } }));
        let said = mac.handle(&picture_ask());
        assert_eq!((said["ok"].clone(), code(&said)), (json!(false), expected), "{word}: {said}");
        assert_eq!(said["reason"], "in the Mac's words", "{word}");
        assert_eq!(asked.locked().len(), 1, "{word}");
    }
}

#[test]
fn a_picture_that_was_not_asked_for_is_not_carried_for_a_window_whatever_the_mac_says_with_the_look() {
    // A Mac that gives a picture and says that nothing protected was in view, in a look that asked for none: the look goes on and the picture does not.
    let (mac, asked) = mac_for_the_agent_that_says(pictured());
    let said = mac.handle(&call("preview", json!({})));
    assert_eq!(said["ok"], true, "{said}");
    let carried = said.to_string();
    for never in [PICTURE, "\"image\"", "\"masked\"", "\"path\""] {
        assert!(!carried.contains(never), "{never}: {carried}");
    }
    assert!(asked.locked()[0].get("image").is_none(), "{:?}", asked.locked());
}
