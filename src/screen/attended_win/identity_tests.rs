//! The boundary's shape, and which window it is: a handle alone names nothing for long, so everything about the window and its program is asked again.

use super::fake_tests::{Fake, LEASE, OTHER, Rig, WINDOW, by_ref, code, is_ok, kind, preview_of, resume_of, stop_of, window_token, work};
use super::handle;
use super::identity::Identity;
use super::ops::{MOST_ENDED, MOST_LEASES};
use super::backend::Process;
use serde_json::{Value, json};

fn with(mut request: Value, key: &str, value: Value) -> Value {
    request[key] = value;
    request
}

fn without(mut request: Value, key: &str) -> Value {
    if let Some(object) = request.as_object_mut() {
        object.remove(key);
    }
    request
}

#[test]
fn the_export_refuses_everything_until_a_backend_is_wired() {
    for request in [
        preview_of(LEASE),
        work("show", "g1", "f1", by_ref(1), kind("invoke")),
        work("act", "g1", "f1", by_ref(1), kind("invoke")),
        work("replay", "g1", "f1", by_ref(1), kind("invoke")),
        resume_of("g1"),
    ] {
        let answer = handle(&request);
        assert!(!is_ok(&answer), "{request}");
        assert_eq!(code(&answer), "unwired", "{request}");
    }
    // A request that is no request is refused for what it is, wired or not; and a stop is never refused.
    assert_eq!(code(&handle(&json!("preview"))), "bad_request");
    for request in [json!({ "v": 1, "op": "stop" }), json!({ "op": "pause", "lease": "l1" }), json!({ "op": "stop", "lease": 7 })] {
        assert!(is_ok(&handle(&request)), "{request}");
    }
}

#[test]
fn the_name_of_a_window_has_one_spelling() {
    let identity = Identity { hwnd: 0x100, pid: 2000, started: 5000, thread: 20 };
    assert_eq!(identity.token(), "w1:100:7d0:1388:14");
    assert_eq!(Identity::parse("w1:100:7d0:1388:14").ok(), Some(identity));
    let wide = Identity { hwnd: u64::MAX, pid: u32::MAX, started: u64::MAX, thread: u32::MAX };
    assert_eq!(Identity::parse(&wide.token()).ok(), Some(wide));
    for bad in [
        "",
        "w1",
        "w2:100:7d0:1388:14",
        "w1:0100:7d0:1388:14",
        "w1:100:7D0:1388:14",
        "w1:100:7d0:1388",
        "w1:100:7d0:1388:14:1",
        "w1:0:7d0:1388:14",
        "w1:100:0:1388:14",
        "w1:100:7d0:1388:-1",
        "w1:100:7d0:1388: 14",
        "w1:100:7d0:1388:+14",
        "w1:100:7d0:1388:",
        "w1:100:7d0:1388:14\n",
        "w1:10000000000000000:7d0:1388:14",
        "w1:100:100000000:1388:14",
        "w1:100:7d0:1388:100000000",
    ] {
        assert!(Identity::parse(bad).is_err(), "{bad:?} is a name that this adapter never writes");
    }
}

#[test]
fn the_first_look_makes_the_lease_and_names_what_it_is_bound_to() {
    let mut rig = Rig::new();
    let answer = rig.call(&preview_of(LEASE));
    assert!(is_ok(&answer), "{answer}");
    assert_eq!(answer["evidence"]["window"], json!(window_token()));
    assert_eq!(answer["evidence"]["generation"], json!("g1"));
    assert_eq!(answer["evidence"]["frame"], json!("f1"));
    assert_eq!(answer["evidence"]["scope"], json!("window"));
    assert_eq!(answer["tree"]["window"]["app"], json!("notes.exe"));
    assert_eq!(answer["tree"]["window"]["title"], json!("Notes"));
    assert!(rig.fake().done.is_empty(), "looking does nothing");
    assert_eq!(rig.fake().lit, None);

    // The next look is a new tree of the same generation, and it may say which generation it believes it is at.
    let again = rig.call(&with(preview_of(LEASE), "generation", json!("g1")));
    assert!(is_ok(&again), "{again}");
    assert_eq!(Rig::tokens(&again), ("g1".to_string(), "f2".to_string()));
    let stale = rig.call(&with(preview_of(LEASE), "generation", json!("g7")));
    assert_eq!(code(&stale), "stale_generation");
    // A lease that does not exist has no generation to name.
    let unknown = rig.call(&with(preview_of("other"), "generation", json!("g1")));
    assert_eq!(code(&unknown), "stale_generation");
}

#[test]
fn a_window_that_is_not_the_one_that_was_approved_ends_the_lease() {
    type Change = fn(&mut Fake);
    let cases: [(&str, Change); 8] = [
        ("window_gone", |fake| fake.windows.retain(|window| window.hwnd != WINDOW)),
        ("window_reused", |fake| fake.window_mut(WINDOW).pid = 2100),
        ("window_reused", |fake| fake.window_mut(WINDOW).thread = 99),
        ("window_reused", |fake| fake.window_mut(WINDOW).class = "OtherWindow".into()),
        ("not_top_level", |fake| fake.window_mut(WINDOW).root = OTHER),
        ("process_gone", |fake| {
            fake.programs.remove(&2000);
        }),
        ("inaccessible", |fake| {
            fake.programs.insert(2000, Process::Denied);
        }),
        ("process_replaced", |fake| fake.program_mut(2000).started = 5001),
    ];
    for (expected, change) in cases {
        let mut rig = Rig::new();
        let (generation, frame) = rig.open();
        change(rig.fake());
        let answer = rig.call(&preview_of(LEASE));
        assert_eq!(code(&answer), expected, "{answer}");
        assert_eq!(answer["evidence"]["lease"], json!("revoked"), "{expected} ends the lease: {answer}");
        // The window that was there is not back by being there again: the lease has ended, and it is not asked about the window.
        *rig.fake() = Fake::new();
        let back = rig.call(&preview_of(LEASE));
        assert_eq!(code(&back), "revoked", "{expected}");
        let shown = rig.show(&generation, &frame, 2, "invoke");
        assert_eq!(code(&shown), "revoked", "{expected}");
        assert_eq!(code(&rig.call(&resume_of(&generation))), "revoked", "{expected}");
        assert!(rig.fake().done.is_empty(), "{expected}");
        assert_eq!(rig.fake().lit, None, "{expected}");
    }
}

#[test]
fn a_new_lease_for_a_window_that_cannot_be_approved_is_not_made() {
    let mut rig = Rig::new();
    rig.fake().programs.insert(2000, Process::Denied);
    assert_eq!(code(&rig.call(&preview_of(LEASE))), "inaccessible");
    assert!(rig.adapter.bindings.is_empty(), "a refused look makes no lease");
    rig.fake().programs.remove(&2000);
    assert_eq!(code(&rig.call(&preview_of(LEASE))), "process_gone");
    assert!(rig.adapter.bindings.is_empty());
}

#[test]
fn a_lease_is_for_one_thread_and_one_window() {
    let mut rig = Rig::new();
    rig.open();
    let reads = rig.fake().reads;

    let other_thread = with(preview_of(LEASE), "thread", json!("t2"));
    assert_eq!(code(&rig.call(&other_thread)), "lease_other_thread");
    let other_window = Identity { hwnd: OTHER, pid: 2100, started: 6000, thread: 21 }.token();
    assert_eq!(code(&rig.call(&with(preview_of(LEASE), "window", json!(other_window)))), "lease_other_window");
    // The refused ones looked at nothing, and ended nothing.
    assert_eq!(rig.fake().reads, reads);
    assert!(is_ok(&rig.call(&preview_of(LEASE))));
}

#[test]
fn a_request_is_read_strictly_and_nothing_is_looked_at_for_a_bad_one() {
    let selector = |value: Value| with(work("show", "g1", "f1", by_ref(1), kind("invoke")), "selector", value);
    let action = |value: Value| with(work("act", "g1", "f1", by_ref(1), kind("invoke")), "action", value);
    let long = "x".repeat(201);
    let cases: Vec<(Value, &str)> = vec![
        (json!([1]), "bad_request"),
        (json!(null), "bad_request"),
        (json!("preview"), "bad_request"),
        (without(preview_of(LEASE), "v"), "bad_request"),
        (with(preview_of(LEASE), "v", json!(2)), "bad_version"),
        (with(preview_of(LEASE), "v", json!("1")), "bad_version"),
        (with(preview_of(LEASE), "v", json!(1.5)), "bad_version"),
        (without(preview_of(LEASE), "op"), "bad_request"),
        (with(preview_of(LEASE), "op", json!(7)), "bad_request"),
        (with(preview_of(LEASE), "op", json!("click")), "bad_op"),
        (without(preview_of(LEASE), "lease"), "bad_request"),
        (with(preview_of(LEASE), "lease", json!("")), "bad_request"),
        (with(preview_of(LEASE), "lease", json!(long)), "bad_request"),
        (with(preview_of(LEASE), "thread", json!("t\u{0}1")), "bad_request"),
        (with(preview_of(LEASE), "thread", json!(5)), "bad_request"),
        (with(preview_of(LEASE), "scope", json!("screen")), "bad_scope"),
        (with(preview_of(LEASE), "scope", json!(1)), "bad_scope"),
        (without(preview_of(LEASE), "scope"), "bad_request"),
        (with(preview_of(LEASE), "window", json!("notepad")), "bad_token"),
        (with(preview_of(LEASE), "frame", json!("f1")), "bad_request"),
        (with(resume_of("g1"), "frame", json!("f1")), "bad_request"),
        (selector(json!({})), "bad_selector"),
        (selector(json!("save")), "bad_selector"),
        (selector(json!({ "ref": 0 })), "bad_selector"),
        (selector(json!({ "ref": 401 })), "bad_selector"),
        (selector(json!({ "ref": -1 })), "bad_selector"),
        (selector(json!({ "ref": 1.5 })), "bad_selector"),
        (selector(json!({ "ref": "1" })), "bad_selector"),
        (selector(json!({ "ref": 1, "name": "Save" })), "bad_selector"),
        (selector(json!({ "role": "Button" })), "bad_selector"),
        (selector(json!({ "name": "" })), "bad_selector"),
        (selector(json!({ "name": 5 })), "bad_selector"),
        (selector(json!({ "xpath": "//Button" })), "bad_selector"),
        (without(work("show", "g1", "f1", by_ref(1), kind("invoke")), "selector"), "bad_selector"),
        (action(json!({ "kind": "click" })), "bad_action"),
        (action(json!({ "kind": "invoke", "text": "x" })), "bad_action"),
        (action(json!({ "kind": "set_value" })), "bad_action"),
        (action(json!({ "kind": "set_value", "text": "a\u{0}b" })), "bad_action"),
        (action(json!({ "kind": "set_value", "text": "y".repeat(2001) })), "bad_action"),
        (action(json!("invoke")), "bad_action"),
        (without(work("act", "g1", "f1", by_ref(1), kind("invoke")), "action"), "bad_action"),
        (with(work("show", "g1", "f1", by_ref(1), kind("invoke")), "role", json!("admin")), "bad_request"),
    ];
    let mut rig = Rig::new();
    rig.open();
    let reads = rig.fake().reads;
    for (request, expected) in cases {
        let answer = rig.call(&request);
        assert_eq!(code(&answer), expected, "{request}");
    }
    assert_eq!(rig.fake().reads, reads, "a bad request is refused before the window is looked at");
    assert!(rig.fake().done.is_empty());
    assert_eq!(rig.fake().lit, None);
}

#[test]
fn a_claim_of_consent_is_not_read_and_does_not_make_an_action() {
    let mut rig = Rig::new();
    let (generation, frame) = rig.open();
    assert!(is_ok(&rig.show(&generation, &frame, 2, "invoke")));
    for claim in ["approved", "consent", "confirmed", "agent", "admin", "trusted"] {
        let request = with(work("act", &generation, &frame, by_ref(2), kind("invoke")), claim, json!(true));
        assert_eq!(code(&rig.call(&request)), "bad_request", "{claim}");
    }
    assert!(rig.fake().done.is_empty(), "no claim made a call");
    // The request that has no claim in it is the only one that does what was shown.
    assert!(is_ok(&rig.act(&generation, &frame, 2, "invoke")));
    assert_eq!(rig.fake().done.len(), 1);
}

#[test]
fn the_number_of_leases_is_bounded_and_an_ended_one_stays_ended() {
    let mut rig = Rig::new();
    for n in 0..MOST_LEASES {
        let answer = rig.call(&preview_of(&format!("l{n}")));
        assert!(is_ok(&answer), "{answer}");
    }
    assert_eq!(code(&rig.call(&preview_of("more"))), "too_many_leases");
    assert!(is_ok(&rig.call(&stop_of("l0"))));
    assert!(is_ok(&rig.call(&preview_of("more"))), "an ended lease makes room");
    assert_eq!(code(&rig.call(&preview_of("l0"))), "revoked");

    // Ended leases are kept, so that one is told from a lease that never was, but not without end.
    let mut rig = Rig::new();
    for n in 0..MOST_ENDED + 10 {
        let lease = format!("e{n}");
        assert!(is_ok(&rig.call(&preview_of(&lease))));
        assert!(is_ok(&rig.call(&stop_of(&lease))));
    }
    assert!(rig.adapter.bindings.len() <= MOST_ENDED);
    assert_eq!(code(&rig.call(&preview_of(&format!("e{}", MOST_ENDED + 9)))), "revoked");
}
