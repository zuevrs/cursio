//! «Повтори сам» and «повтори в новой сборке»: repeating the kept steps with no hand on the window is work, so the authority to do is asked for first, on the screen and for a
//! window; in a build made after a fix the window is another one, so nothing of the old one is carried over and the tree is looked at first.

use super::roundtrip::{host_of, person, rig};
use super::*;
use crate::screen::attended;

/// The host's facts when the Thread has kept steps to repeat, over the lease `lease` (none: nothing is lent).
fn keeping(lease: Option<Value>) -> Value {
    let mut host = host(lease);
    host["voice"] = json!({"capture": "c1", "can_replay": true});
    host
}

/// A lease of the window of the build made after a fix: another lease, another window and generation, and no look at it yet.
fn fresh(authority: &str) -> Value {
    let mut lease = lease(authority);
    lease["id"] = json!("l2");
    lease["window"] = json!("w2");
    lease["generation"] = json!("g2");
    lease["frame"] = json!(null);
    lease
}

#[test]
fn repeating_alone_asks_for_the_authority_first_where_none_to_work_was_given() {
    for (what, host) in [("nothing is lent", keeping(None)), ("only looking is lent", keeping(Some(lease("view"))))] {
        let out = handle(&said(&host, "Повтори сам"));
        assert_eq!((out["ok"].as_bool(), route(&out), why_of(&out), out["consume"].as_bool()), (Some(true), "ask", "needs_authority", Some(true)), "{what}");
        assert!(out.get("request").is_none(), "{what}: an authority is not a request: {out}");
        assert_eq!(out["authority"], json!({"needed": true, "scope": "window", "level": "do", "given": "on_screen"}), "{what}");
        assert_eq!((out["next"].clone(), out["within_ms"].clone()), (json!("ask_again"), json!(ASK_AGAIN_WITHIN_MS)), "{what}");
    }
}

#[test]
fn with_the_authority_given_the_kept_steps_are_asked_for_whole_and_by_what_they_are() {
    let out = handle(&said(&keeping(Some(lease("do"))), "Повтори сам"));
    assert_eq!((out["ok"].as_bool(), route(&out), why_of(&out), out["consume"].as_bool()), (Some(true), "ask", "replay", Some(true)));
    assert_eq!(out["request"], json!({"v": 1, "op": "replay", "thread": "t1", "lease": "l1", "window": "w1", "generation": "g1"}));
    assert!(out["request"].get("recipe").is_none(), "the steps are the Thread's own, and are not sent by a word");
    assert_eq!(out["evidence"], json!({"heard": "voice", "intent": "replay", "fresh": false, "found_by": "meaning"}));
    assert!(out.get("authority").is_none());
}

#[test]
fn nothing_kept_is_nothing_to_repeat() {
    for (what, lease) in [("no lease", None), ("a lease to look", Some(lease("view"))), ("a lease to work", Some(lease("do")))] {
        let out = handle(&said(&host(lease), "Повтори сам"));
        assert_eq!((route(&out), why_of(&out)), ("pass", "nothing_to_repeat"), "{what}");
        assert!(out.get("authority").is_none() && out.get("request").is_none(), "{what}");
    }
}

#[test]
fn a_held_window_and_a_display_are_not_repeated_on() {
    let mut held = lease("do");
    held["paused"] = json!(true);
    let out = handle(&said(&keeping(Some(held)), "Повтори сам"));
    assert_eq!((route(&out), why_of(&out), code_of(&out)), ("refuse", "held", "paused"));
    let mut display = lease("view");
    display["scope"] = json!("display");
    let out = handle(&said(&keeping(Some(display)), "Повтори сам"));
    assert_eq!((route(&out), why_of(&out), code_of(&out)), ("refuse", "view_only", "view_only"));
}

#[test]
fn every_phrase_for_a_repeat_is_said_whole() {
    let alone = [
        "Повтори сам",
        "повтори это сам",
        "Повтори самостоятельно.",
        "сделай сам",
        "Сделай это сам",
        "replay it yourself",
        "Repeat it yourself",
        "do it yourself",
        "Do it on your own",
    ];
    for text in alone {
        let out = handle(&said(&keeping(Some(lease("do"))), text));
        assert_eq!((route(&out), why_of(&out), out["evidence"]["fresh"].clone()), ("ask", "replay", json!(false)), "{text}");
    }
    let in_the_new_build = ["Повтори в новой сборке", "повтори на новом билде", "Повтори после исправления", "проверь в новой сборке", "replay on the new build", "Run it again on the new build"];
    for text in in_the_new_build {
        let mut seen = keeping(Some(lease("do")));
        seen["seen"] = json!({"frame": "f1", "tree": {"ref": "e0", "role": "window"}});
        let out = handle(&said(&seen, text));
        assert_eq!((route(&out), why_of(&out), out["evidence"]["fresh"].clone()), ("ask", "replay", json!(true)), "{text}");
    }
    for text in ["повтори", "повтори сам завтра", "не повторяй сам", "do not repeat it yourself", "повтори, пожалуйста, что ты сделал", "do it yourself later"] {
        let out = handle(&said(&keeping(Some(lease("do"))), text));
        assert_eq!((route(&out), why_of(&out)), ("pass", "not_for_the_screen"), "{text}");
    }
}

#[test]
fn a_repeat_in_a_new_build_looks_at_the_new_window_first_and_carries_nothing_over() {
    // The host still holds the look at the old build; the lease is the new window's, which nobody has looked at.
    let mut host = keeping(Some(fresh("do")));
    host["seen"] = json!({"frame": "f1", "tree": {"ref": "e0", "role": "window", "name": "Fixture", "children": [{"ref": "e1", "role": "button", "name": "Save"}]}});
    let out = handle(&said(&host, "Повтори в новой сборке"));
    assert_eq!((route(&out), why_of(&out), out["next"].as_str()), ("ask", "look_first", Some("ask_again")), "{out}");
    assert_eq!(out["request"], json!({"v": 1, "op": "preview", "thread": "t1", "lease": "l2", "window": "w2", "generation": "g2"}));
    let carried = out["request"].to_string();
    assert!(!carried.contains("l1") && !carried.contains("w1") && !carried.contains("g1") && !carried.contains("f1"), "nothing of the old window: {carried}");
    assert!(out["request"].get("frame").is_none() && out["request"].get("selector").is_none());

    // Looked at, it is repeated on the new window's own identity.
    let mut looked_at = fresh("do");
    looked_at["frame"] = json!("f2");
    let mut host = keeping(Some(looked_at));
    host["seen"] = json!({"frame": "f2", "tree": {"ref": "e0", "role": "window"}});
    let out = handle(&said(&host, "Повтори в новой сборке"));
    assert_eq!((route(&out), why_of(&out)), ("ask", "replay"), "{out}");
    assert_eq!(out["request"], json!({"v": 1, "op": "replay", "thread": "t1", "lease": "l2", "window": "w2", "generation": "g2"}));
    assert_eq!(out["evidence"]["fresh"], json!(true));
}

#[test]
fn the_new_window_is_asked_for_its_authority_again() {
    // What was given for the old window is not the new window's: the host's lease for it only looks.
    let out = handle(&said(&keeping(Some(fresh("view"))), "Повтори в новой сборке"));
    assert_eq!((route(&out), why_of(&out)), ("ask", "needs_authority"), "{out}");
    assert!(out.get("request").is_none());
    let out = handle(&said(&keeping(None), "повтори в новой сборке"));
    assert_eq!((route(&out), why_of(&out)), ("ask", "needs_authority"), "the old lease ended with the old window");
}

#[test]
fn what_the_voice_asks_for_a_repeat_is_read_by_the_boundary_and_does_nothing_by_itself() {
    let rig = rig();
    let grant = rig.grant("t1", attended::Authority::Do);
    let looked = rig.look("t1", &grant);
    let mut host = host_of(&grant, "do", false, Some(&looked));
    host["voice"] = json!({"capture": "c1", "can_replay": true});
    let words = json!({"v": 1, "host": host, "utterance": {"kind": "final", "text": "Повтори сам", "capture": "c1"}});
    let out = handle(&words);
    assert_eq!((route(&out), why_of(&out)), ("ask", "replay"), "{out}");
    assert!(attended::Request::parse(&out["request"]).is_ok(), "the boundary reads what the voice asks: {}", out["request"]);
    // A Thread that has worked nothing has nothing to repeat: the controller says so, and nothing is touched by the asking.
    let reply = rig.ask(&person(), out["request"].clone());
    assert_eq!((reply["ok"].clone(), reply["code"].clone()), (json!(false), json!("not_found")), "{reply}");
    assert!(rig.fake.clicks().is_empty() && rig.fake.typed().is_empty());
}

#[test]
fn a_repeat_after_a_fix_goes_round_the_controller_on_the_new_windows_own_lease() {
    let rig = rig();
    let old = rig.grant("t1", attended::Authority::Do);
    let looked = rig.look("t1", &old);
    // The build is made again: the window is another one, and the lease for the old one is over.
    rig.fake.recreate();
    rig.look("t1", &old);
    assert_eq!(rig.controller.lease_of("t1"), None, "a lease is for the window it was given for");
    // The words are heard with the old look still in the host's hands and nothing lent: the authority is asked for again.
    let mut nothing_lent = json!({"thread": "t1", "caller": "person", "now_ms": 1_000, "voice": {"capture": "c1", "can_replay": true}});
    nothing_lent["seen"] = json!({"frame": looked["frame"], "tree": looked["tree"]});
    let words = |host: &Value| json!({"v": 1, "host": host, "utterance": {"kind": "final", "text": "Повтори в новой сборке", "capture": "c1"}});
    let out = handle(&words(&nothing_lent));
    assert_eq!((route(&out), why_of(&out)), ("ask", "needs_authority"), "{out}");

    // The person gives the new window by hand; the voice is asked again, and looks first, with the new lease's own words.
    let new = rig.grant("t1", attended::Authority::Do);
    assert_ne!(new.lease, old.lease);
    let mut host = host_of(&new, "do", false, None);
    host["voice"] = json!({"capture": "c1", "can_replay": true});
    host["seen"] = nothing_lent["seen"].clone();
    let first = handle(&words(&host));
    assert_eq!((route(&first), why_of(&first)), ("ask", "look_first"), "{first}");
    assert_eq!(first["request"]["lease"], json!(new.lease));
    let seen = rig.ask(&person(), first["request"].clone());
    assert_eq!(seen["ok"], json!(true), "{seen}");

    let mut host = host_of(&new, "do", false, Some(&seen));
    host["voice"] = json!({"capture": "c1", "can_replay": true});
    let second = handle(&words(&host));
    assert_eq!((route(&second), why_of(&second)), ("ask", "replay"), "{second}");
    assert_eq!((second["request"]["lease"].clone(), second["request"]["generation"].clone()), (json!(new.lease), json!(new.generation)));
    assert!(attended::Request::parse(&second["request"]).is_ok(), "{}", second["request"]);
}

#[test]
fn a_repeat_after_a_fix_is_worked_through_the_controller_by_what_the_elements_are() {
    let rig = rig();
    let old = rig.grant("t1", attended::Authority::Do);
    let looked = rig.look("t1", &old);
    let clicked = rig.click("t1", &old, &looked["frame"], "Save");
    assert_eq!(clicked["ok"], json!(true), "{clicked}");
    assert_eq!(rig.fake.clicks(), ["Save"]);

    // The fix is built: the window is another one, and the person lends it by hand.
    rig.fake.recreate();
    rig.look("t1", &old);
    let new = rig.grant("t1", attended::Authority::Do);
    let seen = rig.look("t1", &new);
    let mut host = host_of(&new, "do", false, Some(&seen));
    host["voice"] = json!({"capture": "c1", "can_replay": true});
    let out = handle(&json!({"v": 1, "host": host, "utterance": {"kind": "final", "text": "Повтори сам", "capture": "c1"}}));
    assert_eq!((route(&out), why_of(&out)), ("ask", "replay"), "{out}");

    // The controller finds the element again by what it is, in the new window, as an act of its own: nothing of the old window is used.
    let done = rig.ask(&person(), out["request"].clone());
    assert_eq!(done["ok"], json!(true), "{done}");
    assert_eq!(done["evidence"], json!({"replayed": 1, "of": 1}));
    assert_eq!(rig.fake.clicks(), ["Save", "Save"]);
}
