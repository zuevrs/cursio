//! Counts: requests, refusals and why, frames and pictures given, time, and what an agent lacked. They are read by a person and decide nothing.

use super::super::counts::Counts;
use super::kit::Rig;
use serde_json::json;
use std::time::Duration;

#[test]
fn requests_refusals_frames_and_pictures_are_counted_by_what_they_were() {
    let rig = Rig::new();
    let (frame, _) = rig.look();
    rig.call(json!({ "op": "preview", "frame": frame, "image": {} }));
    // Showing uses the current preview. A completed press retires it.
    rig.call(json!({ "op": "show", "frame": frame, "selector": { "id": "b2" }, "action": { "kind": "press" } }));
    rig.call(json!({ "op": "act", "frame": frame, "selector": { "id": "b1" }, "action": { "kind": "press" } }));
    rig.call(json!({ "op": "act", "frame": "frame-9", "selector": { "id": "b1" }, "action": { "kind": "press" } }));
    rig.call(json!({ "op": "act", "frame": frame, "selector": { "role": "button", "x": 1 }, "action": { "kind": "press" } }));
    rig.call(json!({ "op": "bogus" }));
    let counts = rig.attended.counts();
    assert_eq!(counts.requests, 7);
    assert_eq!(counts.refused, 3, "a frame that was never given, a place, and a word that is no op");
    assert_eq!((counts.frames, counts.pictures), (1, 1));
    assert_eq!(counts.by_op.get("preview"), Some(&2));
    assert_eq!(counts.by_op.get("act"), Some(&2));
    assert_eq!(counts.by_op.get("show"), Some(&1));
    assert_eq!(counts.by_op.get("unread"), Some(&2), "a request that could not be read is counted as one that was not");
    assert_eq!((counts.why.get("look_first"), counts.why.get("place"), counts.why.get("malformed")), (Some(&1), Some(&1), Some(&1)));
    assert_eq!(counts.timed, 7);
    let json = counts.to_json();
    assert_eq!((json["requests"].clone(), json["refused"].clone(), json["by_op"]["act"].clone()), (json!(7), json!(3), json!(2)));
    assert_eq!(json["why"]["place"], 1);
}

#[test]
fn what_an_agent_lacks_is_counted_for_the_thread_and_for_the_ask() {
    let rig = Rig::of(super::super::Origin::Person, false);
    assert_eq!(rig.attended.counts().missing.get("images"), Some(&1), "the Thread was bound without pictures");
    let json = rig.attended.counts().to_json();
    assert_eq!(json["missing"]["images"], 1);
    assert_eq!(json["latency"]["timed"], 0);
    assert!(json["latency"]["mean_micros"].is_null(), "nothing was timed, so there is no mean");
}

#[test]
fn the_time_of_a_request_is_kept_as_a_total_a_mean_and_the_longest() {
    let mut counts = Counts::default();
    assert_eq!(counts.mean_micros(), None);
    let ok = json!({ "ok": true });
    for micros in [100, 300, 200] {
        counts.seen("preview", &ok, Duration::from_micros(micros));
    }
    assert_eq!((counts.timed, counts.micros_total, counts.micros_most), (3, 600, 300));
    assert_eq!(counts.mean_micros(), Some(200));
    counts.seen("act", &ok, Duration::MAX);
    assert_eq!(counts.micros_most, u64::MAX, "a time too long for a count is the largest count");
    assert_eq!(counts.micros_total, u64::MAX, "and the total does not wrap");
}

#[test]
fn a_core_cannot_grow_what_is_kept_by_the_reasons_it_gives() {
    let mut counts = Counts::default();
    for n in 0..100 {
        let said = json!({ "ok": false, "evidence": { "code": format!("reason-{n}") } });
        counts.seen("act", &said, Duration::ZERO);
    }
    counts.seen("act", &json!({ "ok": false }), Duration::ZERO);
    assert!(counts.why.len() <= 34, "{} reasons are kept", counts.why.len());
    assert_eq!(counts.why.get("other"), Some(&68));
    assert_eq!(counts.why.get("core"), Some(&1), "a refusal that gave no code is the core's own");
    assert_eq!(counts.refused, 101);
    counts.seen("act", &json!({ "ok": false, "evidence": { "code": "reason-0" } }), Duration::ZERO);
    assert_eq!(counts.why.get("reason-0"), Some(&2), "a reason that is kept goes on being counted by name");
}
