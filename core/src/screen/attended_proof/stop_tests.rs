//! The person's stop (double Esc, the button on the strip, the word) and the agent's own: the lease is over at once, nothing the agent had begun goes on, and
//! nothing old works again. The detector of the two Esc is the host's and is not here; what it must call is `stop`, and that is what is proven.

use super::bench::{Bench, by};
use super::fixture::Build;
use crate::screen::attended::{Asker, Authority, Caller, Event};
use crate::unpoisoned::Locked as _;
use serde_json::{Value, json};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};

const THREAD: &str = "thread-1";

fn code(reply: &Value) -> &str {
    reply["code"].as_str().unwrap_or("")
}

fn save_a() -> Value {
    by("button", "Save", &[("toolbar", "Main")])
}

fn stop() -> Value {
    json!({ "v": 1, "op": "stop" })
}

fn ended(bench: &Bench) -> usize {
    bench.told().iter().filter(|event| matches!(event, Event::Ended { .. })).count()
}

/// A stop does not queue behind what the policy is deciding: it returns while the decision is still being waited for, and the press that was being decided on
/// is not made when the decision comes.
#[test]
fn a_stop_does_not_wait_for_the_policy_and_the_press_it_was_deciding_is_never_made() {
    let bench = Bench::new(Build::A);
    let grant = bench.grant(THREAD, Authority::Do);
    let seen = bench.look(THREAD, &grant);
    let (asked_tx, asked_rx) = mpsc::channel::<()>();
    let (go_tx, go_rx) = mpsc::channel::<()>();
    let (asked_tx, go_rx) = (Mutex::new(asked_tx), Mutex::new(go_rx));
    *bench.during.locked() = Some(Arc::new(move || {
        asked_tx.locked().send(()).expect("the test is listening");
        go_rx.locked().recv().expect("the test lets the policy answer");
    }));
    let pressed = std::thread::scope(|scope| {
        let pressing = scope.spawn(|| bench.work(THREAD, &grant, &seen["frame"], save_a(), json!("click")));
        asked_rx.recv().expect("the policy was asked");
        let stopped = bench.controller.handle(&Bench::person(), &stop());
        assert_eq!(stopped["ok"], true, "{stopped}");
        assert!(!pressing.is_finished(), "the stop came back while the policy was still being waited for");
        assert_eq!(bench.fixture.stops(), 1, "and the app was told at once");
        go_tx.send(()).expect("the policy is waiting");
        pressing.join().expect("the press ended")
    });
    assert_eq!(code(&pressed), "revoked", "{pressed}");
    assert!(bench.fixture.input().is_empty());
    assert_eq!(ended(&bench), 1);
}

/// The same in the middle of typing, where the waiting is in the app: the stop returns and the app is told while the third letter is still to be typed.
#[test]
fn a_stop_in_the_middle_of_typing_returns_at_once_and_the_rest_is_not_typed() {
    let bench = Bench::new(Build::A);
    let grant = bench.grant(THREAD, Authority::Do);
    let seen = bench.look(THREAD, &grant);
    let (typing_tx, typing_rx) = mpsc::channel::<()>();
    let (go_tx, go_rx) = mpsc::channel::<()>();
    let (typing_tx, go_rx) = (Mutex::new(typing_tx), Mutex::new(go_rx));
    bench.fixture.after_input(move |delivered| {
        if delivered == 2 {
            typing_tx.locked().send(()).expect("the test is listening");
            go_rx.locked().recv().expect("the test lets the typing go on");
        }
    });
    let typed = std::thread::scope(|scope| {
        let typing = scope.spawn(|| {
            bench.work(THREAD, &grant, &seen["frame"], by("textfield", "Name", &[]), json!({ "kind": "type", "text": "Ada Lovelace" }))
        });
        typing_rx.recv().expect("two letters were typed");
        let stopped = bench.controller.handle(&Bench::person(), &stop());
        assert_eq!(stopped["ok"], true, "{stopped}");
        assert!(!typing.is_finished(), "the stop came back while the typing was still in the app");
        assert_eq!(bench.fixture.stops(), 1);
        go_tx.send(()).expect("the typing is waiting");
        typing.join().expect("the typing ended")
    });
    assert_eq!(typed["ok"], false, "{typed}");
    assert_eq!(bench.fixture.typed(), "Ad");
    assert_eq!(bench.fixture.dropped(), 10);
    assert_eq!(code(&bench.look(THREAD, &grant)), "revoked");
}

#[test]
fn a_stop_ends_every_kind_of_lease_and_a_second_stop_is_harmless() {
    // One that is held back.
    let bench = Bench::new(Build::A);
    let grant = bench.grant(THREAD, Authority::Do);
    bench.controller.handle(&Bench::person(), &json!({ "v": 1, "op": "pause" }));
    assert_eq!(bench.controller.handle(&Bench::person(), &stop())["ok"], true);
    assert_eq!(code(&bench.look(THREAD, &grant)), "revoked");
    // One that is only for looking.
    let bench = Bench::new(Build::A);
    let grant = bench.grant(THREAD, Authority::View);
    assert_eq!(bench.controller.handle(&Bench::person(), &stop())["ok"], true);
    assert_eq!(code(&bench.look(THREAD, &grant)), "revoked");
    // And again, with nothing left to stop: it says so and does nothing, and the app is told once.
    let again = bench.controller.handle(&Bench::person(), &stop());
    assert_eq!(again["ok"], true, "{again}");
    assert_eq!(bench.fixture.stops(), 1);
    assert_eq!(ended(&bench), 1);
}

#[test]
fn after_a_stop_nothing_old_works_and_only_a_new_yes_lends_the_window_again() {
    let bench = Bench::new(Build::A);
    let grant = bench.grant(THREAD, Authority::Do);
    let seen = bench.look(THREAD, &grant);
    assert_eq!(bench.controller.handle(&Bench::person(), &stop())["ok"], true);

    for reply in [
        bench.look(THREAD, &grant),
        bench.work(THREAD, &grant, &seen["frame"], save_a(), json!("click")),
        bench.show(THREAD, &grant, &seen["frame"], save_a()),
    ] {
        assert_eq!(code(&reply), "revoked", "{reply}");
    }
    // The agent cannot bring it back, and neither can a word of the person's about a lease that is over.
    let own = bench.ask(&Bench::agent(THREAD), json!({ "v": 1, "op": "resume", "lease": grant.lease }));
    assert_eq!(own["ok"], false, "{own}");
    assert!(bench.controller.resume(THREAD).is_err());
    assert!(bench.fixture.input().is_empty());

    // The person's new yes is a new lease, and the old frame is of no use to it.
    let again = bench.grant(THREAD, Authority::Do);
    assert_ne!(again.lease, grant.lease);
    let old = bench.work(THREAD, &again, &seen["frame"], save_a(), json!("click"));
    assert_eq!(code(&old), "stale", "{old}");
    assert!(bench.fixture.input().is_empty());
    let fresh = bench.look(THREAD, &again);
    assert_eq!(bench.work(THREAD, &again, &fresh["frame"], save_a(), json!("click"))["ok"], true);
}

#[test]
fn an_agent_may_stop_its_own_lease_and_no_other_thread_may_stop_it() {
    let bench = Bench::new(Build::A);
    let grant = bench.grant(THREAD, Authority::Do);
    bench.open("thread-2");
    let other = bench.ask(&Asker::new("thread-2", Caller::Agent), stop());
    assert_ne!(other["ok"], true, "{other}");
    assert_eq!(bench.look(THREAD, &grant)["ok"], true, "the lease of the first Thread stands");
    assert_eq!(bench.fixture.stops(), 0);

    let own = bench.ask(&Bench::agent(THREAD), stop());
    assert_eq!(own["ok"], true, "{own}");
    assert_eq!(code(&bench.look(THREAD, &grant)), "revoked");
    assert_eq!(bench.fixture.stops(), 1);
}
