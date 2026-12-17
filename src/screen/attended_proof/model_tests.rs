//! What the fixture does as a window behind the boundary: the things a backend must do, so that the proofs that stand on it mean something.

use super::bench::{Bench, by, value_of};
use super::fixture::Build;
use crate::screen::attended::{Authority, Code, Event, Response};
use crate::unpoisoned::Locked as _;
use serde_json::{Value, json};
use std::sync::Arc;

fn code(reply: &Value) -> &str {
    reply["code"].as_str().unwrap_or("")
}

fn save_a() -> Value {
    by("button", "Save", &[("toolbar", "Main")])
}

#[test]
fn a_closed_window_is_gone_and_so_is_one_that_was_made_again_under_its_number() {
    let bench = Bench::new(Build::A);
    let grant = bench.grant("thread-1", Authority::Do);
    bench.fixture.close();
    assert_eq!(code(&bench.look("thread-1", &grant)), "window_gone");

    let bench = Bench::new(Build::A);
    let grant = bench.grant("thread-1", Authority::Do);
    let window = bench.fixture.window();
    bench.fixture.reopen();
    assert_eq!(bench.fixture.window(), window, "the number is the same");
    let reply = bench.look("thread-1", &grant);
    assert_eq!(code(&reply), "window_gone", "{reply}");
    assert!(bench.fixture.input().is_empty());
}

#[test]
fn what_changed_by_itself_is_a_new_frame_and_the_old_one_is_not_clicked_on() {
    let bench = Bench::new(Build::A);
    let grant = bench.grant("thread-1", Authority::Do);
    let seen = bench.look("thread-1", &grant);
    bench.fixture.change();
    let reply = bench.work("thread-1", &grant, &seen["frame"], save_a(), json!("click"));
    assert_eq!(code(&reply), "stale", "{reply}");
    assert!(bench.fixture.input().is_empty());
    let seen = bench.look("thread-1", &grant);
    assert_eq!(bench.work("thread-1", &grant, &seen["frame"], save_a(), json!("click"))["ok"], true);
}

#[test]
fn input_is_not_made_into_a_window_that_is_not_in_front() {
    let bench = Bench::new(Build::A);
    let grant = bench.grant("thread-1", Authority::Do);
    let seen = bench.look("thread-1", &grant);
    bench.fixture.lose_focus();
    let reply = bench.work("thread-1", &grant, &seen["frame"], save_a(), json!("click"));
    assert_eq!(code(&reply), "paused", "{reply}");
    assert!(bench.fixture.input().is_empty());
    assert_eq!(bench.fixture.dropped(), 1);
    // Back in front: whether the lease was held back or not, the person lets it go on, and what the agent sees then is worked on.
    bench.fixture.bring_front();
    bench.controller.resume("thread-1").expect("the person lets it go on");
    let seen = bench.look("thread-1", &grant);
    assert_eq!(bench.work("thread-1", &grant, &seen["frame"], save_a(), json!("click"))["ok"], true);
}

#[test]
fn a_person_who_takes_over_while_the_agent_types_cuts_the_text_where_it_is() {
    let bench = Bench::new(Build::A);
    let grant = bench.grant("thread-1", Authority::Do);
    let seen = bench.look("thread-1", &grant);
    let controller = bench.controller.clone();
    bench.fixture.after_input(move |delivered| {
        if delivered == 3 {
            let held = controller.handle(&Bench::person(), &json!({ "v": 1, "op": "pause" }));
            assert_eq!(held["ok"], true, "{held}");
        }
    });
    let reply = bench.work("thread-1", &grant, &seen["frame"], by("textfield", "Name", &[]), json!({ "kind": "type", "text": "Ada Lovelace" }));
    assert_eq!(code(&reply), "paused", "{reply}");
    assert_eq!(bench.fixture.typed(), "Ada", "what was typed before the person took over stays, the rest is not typed");
    assert_eq!(bench.fixture.dropped(), 9);
    assert_eq!(bench.fixture.pauses(), 1);
    // The lease is held and only the person lets it go on; the agent looks again before it does anything.
    let held = bench.look("thread-1", &grant);
    assert_eq!(code(&held), "paused", "{held}");
    bench.controller.resume("thread-1").expect("the person lets it go on");
    assert_eq!(bench.fixture.resumes(), 1);
    let again = bench.look("thread-1", &grant);
    assert_eq!(again["ok"], true, "{again}");
    assert_eq!(value_of(&again["tree"], "Name").as_deref(), Some("Ada"));
}

#[test]
fn a_stop_in_the_middle_of_typing_ends_the_lease_and_the_text_is_cut() {
    let bench = Bench::new(Build::A);
    let grant = bench.grant("thread-1", Authority::Do);
    let seen = bench.look("thread-1", &grant);
    let controller = bench.controller.clone();
    bench.fixture.after_input(move |delivered| {
        if delivered == 2 {
            controller.handle(&Bench::person(), &json!({ "v": 1, "op": "stop" }));
        }
    });
    let reply = bench.work("thread-1", &grant, &seen["frame"], by("textfield", "Name", &[]), json!({ "kind": "type", "text": "Ada Lovelace" }));
    assert_eq!(reply["ok"], false, "{reply}");
    assert_eq!(bench.fixture.typed(), "Ad");
    assert_eq!(bench.fixture.stops(), 1);
    let next = bench.look("thread-1", &grant);
    assert_eq!(code(&next), "revoked", "{next}");
    assert!(bench.told().iter().any(|event| matches!(event, Event::Ended { .. })));
}

#[test]
fn a_person_who_takes_over_while_the_policy_thinks_keeps_the_click_from_the_window() {
    let bench = Bench::new(Build::A);
    let grant = bench.grant("thread-1", Authority::Do);
    let seen = bench.look("thread-1", &grant);
    let controller = bench.controller.clone();
    *bench.during.locked() = Some(Arc::new(move || {
        controller.handle(&Bench::person(), &json!({ "v": 1, "op": "pause" }));
    }));
    let reply = bench.work("thread-1", &grant, &seen["frame"], save_a(), json!("click"));
    assert_eq!(reply["ok"], false, "{reply}");
    assert!(bench.fixture.input().is_empty(), "nothing was clicked after the person took over");
}

#[test]
fn the_policy_is_told_what_the_window_found_and_its_no_keeps_the_click_back() {
    let bench = Bench::new(Build::A);
    let grant = bench.grant("thread-1", Authority::Do);
    let seen = bench.look("thread-1", &grant);
    *bench.verdict.locked() = Response::no(Code::Denied, "not this one");
    let reply = bench.work("thread-1", &grant, &seen["frame"], save_a(), json!("click"));
    assert_eq!(code(&reply), "denied", "{reply}");
    assert!(bench.fixture.input().is_empty());
    let asked = bench.asked.locked().clone();
    assert_eq!(asked.len(), 1);
    assert_eq!(asked[0]["host"]["target"]["name"], "Save");
    assert_eq!(asked[0]["host"]["target"]["secure"], false);
}

#[test]
fn showing_points_and_acting_works_and_each_reaches_the_window_as_what_it_is() {
    let bench = Bench::new(Build::A);
    let grant = bench.grant("thread-1", Authority::Do);
    let seen = bench.look("thread-1", &grant);
    let shown = bench.show("thread-1", &grant, &seen["frame"], save_a());
    assert_eq!(shown["ok"], true, "{shown}");
    assert_eq!(bench.fixture.shown(), ["Save"]);
    assert!(bench.fixture.input().is_empty(), "pointing touches nothing");
    assert_eq!(bench.work("thread-1", &grant, &seen["frame"], save_a(), json!("click"))["ok"], true);
    // The grant looks first, the agent looks, and each of show and act looks for its element before it does anything.
    assert_eq!(bench.fixture.ops(), ["preview", "preview", "preview", "show", "preview", "act"]);
    assert_eq!(bench.fixture.seen().len(), 6);
    let told = bench.told();
    assert!(matches!(told[0], Event::Lent { .. }) && matches!(told[1], Event::Looked { .. }));
    assert!(told.iter().any(|event| matches!(event, Event::Pointed { .. })));
    assert!(told.iter().any(|event| matches!(event, Event::Worked { kind: "click", .. })));
}

#[test]
fn a_lease_that_ran_out_is_not_worked_and_what_was_typed_is_not_in_the_log() {
    let bench = Bench::new(Build::A);
    let grant = bench.grant_for("thread-1", Authority::Do, 10_000);
    let seen = bench.look("thread-1", &grant);
    let typed = bench.work("thread-1", &grant, &seen["frame"], by("textfield", "Name", &[]), json!({ "kind": "type", "text": "Ada Lovelace" }));
    assert_eq!(typed["ok"], true, "{typed}");
    assert!(!bench.logged().contains("Lovelace"), "the log has the kind of thing and the app, never the words: {}", bench.logged());
    bench.wait(11_000);
    let reply = bench.work("thread-1", &grant, &typed["frame"], save_a(), json!("click"));
    assert_eq!(code(&reply), "expired", "{reply}");
    assert!(bench.fixture.clicks().is_empty());
}
