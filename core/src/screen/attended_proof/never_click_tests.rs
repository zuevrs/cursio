//! What must never reach the app: a click or a key for a window, a Thread, a lease or an element that is not the one the person lent, or on a picture of the
//! window that is not the one it shows now. Each case is a no, says which, and leaves the app exactly as it was; and the right request, made after it, works.

use super::bench::{Bench, by, ref_of};
use super::fixture::Build;
use crate::screen::attended::{Asker, Authority, Caller, Grant};
use crate::unpoisoned::Locked as _;
use serde_json::{Value, json};
use std::sync::Arc;

const THREAD: &str = "thread-1";

fn code(reply: &Value) -> &str {
    reply["code"].as_str().unwrap_or("")
}

fn save() -> Value {
    by("button", "Save", &[("toolbar", "Main")])
}

/// What an agent sends to press Save on the frame it was given.
fn press(grant: &Grant, frame: &Value) -> Value {
    json!({
        "v": 1, "op": "act", "thread": THREAD, "lease": grant.lease, "window": grant.window, "generation": grant.generation,
        "frame": frame, "selector": save(), "action": "click",
    })
}

/// The window lent to a Thread, and a look at it.
fn lent() -> (Bench, Grant, Value) {
    let bench = Bench::new(Build::A);
    let grant = bench.grant(THREAD, Authority::Do);
    let seen = bench.look(THREAD, &grant);
    assert_eq!(seen["ok"], true, "{seen}");
    let frame = seen["frame"].clone();
    (bench, grant, frame)
}

/// The request is a no that says `wanted`, the app did not get a thing, and the same press with nothing wrong in it still works.
fn is_refused(wanted: &str, claim: &str, change: impl FnOnce(&mut Value)) {
    let (bench, grant, frame) = lent();
    let mut request = press(&grant, &frame);
    change(&mut request);
    let reply = bench.ask(&Bench::agent(THREAD), request);
    assert_eq!(reply["ok"], false, "{claim}: {reply}");
    assert_eq!(code(&reply), wanted, "{claim}: {reply}");
    assert!(bench.fixture.input().is_empty(), "{claim}: something reached the app: {:?}", bench.fixture.input());
    let right = bench.ask(&Bench::agent(THREAD), press(&grant, &frame));
    assert_eq!(right["ok"], true, "{claim}: the right request is still answered after the no: {right}");
    assert_eq!(bench.fixture.clicks(), ["Save"]);
}

#[test]
fn a_wrong_window_generation_lease_or_thread_is_refused_and_reaches_nothing() {
    is_refused("wrong_window", "another window", |request| request["window"] = json!("w9"));
    is_refused("stale", "another creation of the window", |request| request["generation"] = json!("g99"));
    is_refused("wrong_lease", "another lease", |request| request["lease"] = json!("lease-99"));
    is_refused("wrong_thread", "a Thread that is not the one asking", |request| request["thread"] = json!("thread-2"));
    is_refused("wrong_window", "the display for a window", |request| request["scope"] = json!("display"));
}

#[test]
fn a_wrong_element_is_refused_and_no_other_is_pressed_in_its_place() {
    is_refused("not_found", "a button the window does not have", |request| {
        request["selector"] = by("button", "Archive", &[("toolbar", "Main")]);
    });
    is_refused("not_found", "the right button in the wrong place", |request| {
        request["selector"] = by("button", "Save", &[("group", "Actions")]);
    });
    is_refused("ambiguous", "a kind of element with two in the window", |request| request["selector"] = json!({ "role": "button" }));
    is_refused("coordinates", "a place on the screen", |request| request["selector"] = json!({ "x": 40, "y": 12 }));
    is_refused("bad_request", "no frame at all", |request| {
        request.as_object_mut().expect("a request is an object").remove("frame");
    });
}

#[test]
fn another_thread_cannot_use_the_lease_of_the_one_the_person_chose() {
    let (bench, grant, frame) = lent();
    bench.open("thread-2");
    let other = Asker::new("thread-2", Caller::Agent);
    let mut request = press(&grant, &frame);
    request.as_object_mut().expect("an object").remove("thread");
    let theirs = bench.ask(&other, request.clone());
    assert_eq!(code(&theirs), "wrong_thread", "{theirs}");
    request["lease"] = json!("lease-99");
    let busy = bench.ask(&other, request);
    assert_eq!(code(&busy), "busy", "{busy}");
    assert!(bench.fixture.input().is_empty());
    // A bot, asking in the right Thread with the right words, prepares and does not click.
    let bot = bench.ask(&Asker::new(THREAD, Caller::Bot), press(&grant, &frame));
    assert_eq!(code(&bot), "bot_prepares", "{bot}");
    assert!(bench.fixture.input().is_empty());
    assert_eq!(bench.ask(&Bench::agent(THREAD), press(&grant, &frame))["ok"], true);
}

#[test]
fn a_frame_that_was_not_the_last_look_is_stale_however_it_came_to_be_old() {
    // The window changed, and the agent looked again: what it decided on before is old.
    let (bench, grant, first) = lent();
    bench.fixture.change();
    let second = bench.look(THREAD, &grant);
    assert_ne!(second["frame"], first, "a window that changed has another frame");
    let old = bench.ask(&Bench::agent(THREAD), press(&grant, &first));
    assert_eq!(code(&old), "stale", "{old}");
    assert!(bench.fixture.input().is_empty());

    // The same frame twice: the first press changed the window, so the frame it was made on is old for the second.
    let done = bench.ask(&Bench::agent(THREAD), press(&grant, &second["frame"]));
    assert_eq!(done["ok"], true, "{done}");
    let again = bench.ask(&Bench::agent(THREAD), press(&grant, &second["frame"]));
    assert_eq!(code(&again), "stale", "{again}");
    assert_eq!(bench.fixture.clicks(), ["Save"], "one press, not two");
    // The frame the first press answered with is the one to go on from.
    let next = bench.ask(&Bench::agent(THREAD), press(&grant, &done["frame"]));
    assert_eq!(next["ok"], true, "{next}");
    assert_eq!(bench.fixture.clicks(), ["Save", "Save"]);
}

#[test]
fn what_changed_between_the_look_and_the_press_is_never_pressed_on() {
    // The person typed by hand after the agent looked.
    let (bench, grant, frame) = lent();
    bench.fixture.person_types("Bob");
    let reply = bench.ask(&Bench::agent(THREAD), press(&grant, &frame));
    assert_eq!(code(&reply), "stale", "{reply}");
    assert!(bench.fixture.clicks().is_empty());
    assert_eq!(bench.fixture.name(), "Bob", "what the person typed is what is there");

    // The window changed while the policy was deciding, after the controller had found the element.
    let (bench, grant, frame) = lent();
    let fixture = bench.fixture.clone();
    *bench.during.locked() = Some(Arc::new(move || fixture.change()));
    let reply = bench.ask(&Bench::agent(THREAD), press(&grant, &frame));
    assert_eq!(code(&reply), "stale", "{reply}");
    assert!(bench.fixture.input().is_empty(), "the policy answered for a window that was not the one that would have been pressed");

    // A `ref` of an older frame of this very window, given with the frame of the newest look.
    let (bench, grant, _) = lent();
    let before = bench.look(THREAD, &grant);
    let old = ref_of(&before["tree"], "Save").expect("the tree names Save");
    bench.fixture.person_types("x");
    let latest = bench.look(THREAD, &grant);
    assert_ne!(latest["frame"], before["frame"]);
    let mut request = press(&grant, &latest["frame"]);
    request["selector"] = json!({ "ref": old });
    let reply = bench.ask(&Bench::agent(THREAD), request);
    assert_eq!(code(&reply), "stale", "{reply}");
    assert!(bench.fixture.clicks().is_empty());
}
