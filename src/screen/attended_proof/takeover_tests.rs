//! The person's hands and eyes come first: when the window leaves the front or the person takes the mouse or the keyboard, what the agent had begun is cut
//! where it is, what was waiting behind it is not done, and nothing is made up for later.

use super::bench::{Bench, by, value_of};
use super::fixture::{Build, Input};
use crate::screen::attended::Authority;
use crate::unpoisoned::Locked as _;
use serde_json::{Value, json};
use std::sync::Mutex;
use std::sync::mpsc;

const THREAD: &str = "thread-1";

fn code(reply: &Value) -> &str {
    reply["code"].as_str().unwrap_or("")
}

fn name_field() -> Value {
    by("textfield", "Name", &[])
}

fn type_words(text: &str) -> Value {
    json!({ "kind": "type", "text": text })
}

fn save_a() -> Value {
    by("button", "Save", &[("toolbar", "Main")])
}

#[test]
fn a_switch_of_focus_in_the_middle_of_typing_cuts_the_rest_and_it_is_not_typed_when_the_window_comes_back() {
    let bench = Bench::new(Build::A);
    let grant = bench.grant(THREAD, Authority::Do);
    let seen = bench.look(THREAD, &grant);
    let fixture = bench.fixture.clone();
    bench.fixture.after_input(move |delivered| {
        if delivered == 3 {
            fixture.lose_focus();
        }
    });
    let reply = bench.work(THREAD, &grant, &seen["frame"], name_field(), type_words("Ada Lovelace"));
    assert_eq!(reply["ok"], false, "{reply}");
    assert_eq!(code(&reply), "paused", "{reply}");
    assert_eq!(bench.fixture.typed(), "Ada", "what was typed before the window left the front stays; the rest is not typed");
    assert_eq!(bench.fixture.dropped(), 9);

    // The window comes back: the nine letters that were cut do not arrive late, and the old picture is not worked on, whether the lease is held or not.
    bench.fixture.bring_front();
    assert_eq!(bench.fixture.typed(), "Ada");
    let old = bench.work(THREAD, &grant, &seen["frame"], save_a(), json!("click"));
    assert_eq!(old["ok"], false, "{old}");
    assert!(bench.fixture.clicks().is_empty());
    bench.controller.resume(THREAD).expect("the person lets it go on");
    let again = bench.look(THREAD, &grant);
    assert_eq!(value_of(&again["tree"], "Name").as_deref(), Some("Ada"));
    assert_eq!(bench.fixture.input().len(), 3, "three keys reached the app and nothing after them");
}

#[test]
fn a_person_who_types_by_hand_over_the_agent_is_not_typed_over_and_the_agent_cannot_go_on_by_itself() {
    let bench = Bench::new(Build::A);
    let grant = bench.grant(THREAD, Authority::Do);
    let seen = bench.look(THREAD, &grant);
    let (controller, fixture) = (bench.controller.clone(), bench.fixture.clone());
    bench.fixture.after_input(move |delivered| {
        if delivered == 3 {
            fixture.person_types("!");
            let held = controller.handle(&Bench::person(), &json!({ "v": 1, "op": "pause" }));
            assert_eq!(held["ok"], true, "{held}");
        }
    });
    let reply = bench.work(THREAD, &grant, &seen["frame"], name_field(), type_words("Ada Lovelace"));
    assert_eq!(code(&reply), "paused", "{reply}");
    assert_eq!(bench.fixture.typed(), "Ada");
    assert_eq!(bench.fixture.name(), "Ada!", "the person's key is in the field after the agent's, and nothing of the agent's after it");

    // Held: the agent can look and work after nothing, and cannot let itself go on.
    let held = bench.look(THREAD, &grant);
    assert_eq!(code(&held), "paused", "{held}");
    let own = bench.ask(&Bench::agent(THREAD), json!({ "v": 1, "op": "resume", "lease": grant.lease }));
    assert_eq!(code(&own), "needs_person", "{own}");
    assert_eq!(bench.fixture.resumes(), 0, "the backend was not told to go on");

    // The person lets it go on. The agent has to look before it does anything, and sees what the person left.
    bench.controller.resume(THREAD).expect("the person lets it go on");
    let blind = bench.work(THREAD, &grant, &seen["frame"], save_a(), json!("click"));
    assert_eq!(code(&blind), "stale", "{blind}");
    assert!(bench.fixture.clicks().is_empty());
    let again = bench.look(THREAD, &grant);
    assert_eq!(value_of(&again["tree"], "Name").as_deref(), Some("Ada!"));
    assert_eq!(bench.work(THREAD, &grant, &again["frame"], save_a(), json!("click"))["ok"], true);
}

/// The person takes over while one request is typing and another is already waiting for its turn behind it: the typing is cut, and the one that waited is
/// not done when its turn comes. It is the same whether it began waiting before the person's hand or after it.
#[test]
fn a_request_waiting_behind_the_one_that_is_typing_is_not_done_after_the_person_took_over() {
    let bench = Bench::new(Build::A);
    let grant = bench.grant(THREAD, Authority::Do);
    let seen = bench.look(THREAD, &grant);
    let (typing_tx, typing_rx) = mpsc::channel::<()>();
    let (go_tx, go_rx) = mpsc::channel::<()>();
    let (typing_tx, go_rx) = (Mutex::new(typing_tx), Mutex::new(go_rx));
    bench.fixture.after_input(move |delivered| {
        if delivered == 1 {
            typing_tx.locked().send(()).expect("the test is listening");
            go_rx.locked().recv().expect("the test lets it go on");
        }
    });
    let (typing_reply, waiting_reply) = std::thread::scope(|scope| {
        let typing = scope.spawn(|| bench.work(THREAD, &grant, &seen["frame"], name_field(), type_words("Ada Lovelace")));
        typing_rx.recv().expect("the typing began");
        let waiting = scope.spawn(|| bench.work(THREAD, &grant, &seen["frame"], save_a(), json!("click")));
        let held = bench.controller.handle(&Bench::person(), &json!({ "v": 1, "op": "pause" }));
        assert_eq!(held["ok"], true, "the person's pause does not wait for the typing: {held}");
        go_tx.send(()).expect("the typing is waiting");
        (typing.join().expect("the typing ended"), waiting.join().expect("the other ended"))
    });
    assert_eq!(code(&typing_reply), "paused", "{typing_reply}");
    assert_eq!(code(&waiting_reply), "paused", "{waiting_reply}");
    assert_eq!(bench.fixture.typed(), "A");
    assert!(bench.fixture.clicks().is_empty(), "the press that waited was not made");
    assert_eq!(bench.fixture.input(), [Input::Key { into: "Name".to_string(), ch: 'A' }]);
}
