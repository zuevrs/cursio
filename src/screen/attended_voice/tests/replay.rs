//! «Повтори сам» and «повтори в новой сборке»: repeating the kept steps with no hand on the window is work, so the authority to do is asked for first, on the screen and for a
//! window. With it the words are the agent's, which repeats under its own lease and finds each element again by what it is; the voice asks for no repeat of its own, only for a
//! look at the window, which holds nothing back, and in a build made after a fix the window is another one, so nothing of the old one is carried over.

use super::roundtrip::rig;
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
fn with_the_authority_given_the_window_is_looked_at_and_the_words_are_also_the_agents() {
    // The words are the agent's, which repeats under its own lease; what the voice asks for is a look and nothing else, and a look is no hold. (They were once answered `pass`,
    // which holds the lease back from the agent they are said to, so the repeat met a held window.)
    let out = handle(&said(&keeping(Some(lease("do"))), "Повтори сам"));
    assert_eq!((out["ok"].as_bool(), route(&out), why_of(&out), out["consume"].as_bool()), (Some(true), "ask", "repeat", Some(false)));
    assert_eq!(out["request"]["op"], json!("preview"), "the voice asks for no repeat: {out}");
    assert!(attended::Request::parse(&out["request"]).is_ok(), "{}", out["request"]);
    assert!(out.get("authority").is_none() && out.get("next").is_none(), "nothing is asked of the person and nothing waits: {out}");
    assert_eq!(out["evidence"]["input"], json!("none"));

    let out = handle(&said(&keeping(Some(lease("do"))), "Повтори в новой сборке"));
    assert_eq!((route(&out), why_of(&out), out["consume"].as_bool(), out["request"]["op"].clone()), ("ask", "repeat_fresh", Some(false), json!("preview")));
}

#[test]
fn where_the_host_says_nothing_is_kept_there_is_nothing_to_repeat_and_where_it_does_not_say_the_agent_finds_out() {
    for (what, lease) in [("no lease", None), ("a lease to look", Some(lease("view"))), ("a lease to work", Some(lease("do")))] {
        let mut nothing_kept = host(lease);
        nothing_kept["voice"] = json!({"capture": "c1", "can_replay": false});
        let out = handle(&said(&nothing_kept, "Повтори сам"));
        assert_eq!((route(&out), why_of(&out)), ("pass", "nothing_to_repeat"), "{what}");
        assert!(out.get("authority").is_none() && out.get("request").is_none(), "{what}");
    }
    let unknown = handle(&said(&host(Some(lease("do"))), "Повтори сам"));
    assert_eq!((route(&unknown), why_of(&unknown)), ("ask", "repeat"), "a host that does not say lets the agent say there is none");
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
        assert_eq!((route(&out), why_of(&out)), ("ask", "repeat"), "{text}");
    }
    let in_the_new_build = ["Повтори в новой сборке", "повтори на новом билде", "Повтори после исправления", "проверь в новой сборке", "replay on the new build", "Run it again on the new build"];
    for text in in_the_new_build {
        let out = handle(&said(&keeping(Some(lease("do"))), text));
        assert_eq!((route(&out), why_of(&out)), ("ask", "repeat_fresh"), "{text}");
    }
    for text in ["повтори", "повтори сам завтра", "не повторяй сам", "do not repeat it yourself", "повтори, пожалуйста, что ты сделал", "do it yourself later"] {
        let out = handle(&said(&keeping(Some(lease("do"))), text));
        assert_eq!((route(&out), why_of(&out)), ("pass", "not_for_the_screen"), "{text}");
    }
}

#[test]
fn the_new_window_is_asked_for_its_authority_again_and_nothing_of_the_old_one_is_carried_over() {
    // What was given for the old window is not the new window's: the host's lease for it only looks, or the old lease ended with the old window.
    let out = handle(&said(&keeping(Some(fresh("view"))), "Повтори в новой сборке"));
    assert_eq!((route(&out), why_of(&out)), ("ask", "needs_authority"), "{out}");
    assert!(out.get("request").is_none());
    let out = handle(&said(&keeping(None), "повтори в новой сборке"));
    assert_eq!((route(&out), why_of(&out)), ("ask", "needs_authority"), "the old lease ended with the old window");

    // The host still holds the look at the old build, and the lease is the new window's: the look that is asked for is of the new window, with its own lease, window and
    // generation and no frame, and names nothing of the old build.
    let mut host = keeping(Some(fresh("do")));
    host["seen"] = json!({"frame": "f1", "tree": {"ref": "e0", "role": "window", "name": "Fixture", "children": [{"ref": "e1", "role": "button", "name": "Save"}]}});
    let out = handle(&said(&host, "Повтори в новой сборке"));
    assert_eq!((route(&out), why_of(&out)), ("ask", "repeat_fresh"), "{out}");
    let asked = &out["request"];
    assert_eq!((asked["lease"].clone(), asked["window"].clone(), asked["generation"].clone()), (json!("l2"), json!("w2"), json!("g2")), "{out}");
    assert!(asked.get("frame").is_none() && asked.get("selector").is_none(), "{out}");
    let carried = out.to_string();
    for id in ["l1", "w1", "g1", "f1", "e1"] {
        assert!(!carried.contains(&format!("\"{id}\"")), "{id} is carried: {carried}");
    }
}

#[test]
fn a_repeat_after_a_fix_is_the_agents_under_the_new_windows_own_lease_and_nothing_holds_it_back() {
    let rig = rig();
    let old = rig.grant("t1", attended::Authority::Do);
    let looked = rig.look("t1", &old);
    let clicked = rig.click("t1", &old, &looked["frame"], "Save");
    assert_eq!(clicked["ok"], json!(true), "{clicked}");
    assert_eq!(rig.fake.clicks(), ["Save"]);

    // The fix is built: the window is another one, and the lease for the old one is over.
    rig.fake.recreate();
    rig.look("t1", &old);
    assert_eq!(rig.controller.lease_of("t1"), None, "a lease is for the window it was given for");

    // The words are heard by the controller, as a person's: with nothing lent the authority is asked for again, and nothing is done.
    let words = json!({"kind": "final", "source": "voice", "text": "Повтори в новой сборке", "capture": "c1"});
    let mic = attended::Mic { capture: "c1".to_string(), latest: 0 };
    assert_eq!(rig.controller.hear(&handle, "t1", &words, Some(&mic)), attended::Heard::Ignore);

    // The person lends the new window by hand. The window is looked at for the agent, and the words go on to it too.
    let new = rig.grant("t1", attended::Authority::Do);
    assert_ne!(new.lease, old.lease);
    let heard = rig.controller.hear(&handle, "t1", &words, Some(&mic));
    let attended::Heard::Asked { consume, reply } = heard else { panic!("the words were not taken for a look: {heard:?}") };
    assert!(!consume, "the words are also the agent's");
    assert_eq!(reply["ok"], json!(true), "{reply}");
    assert!(reply["tree"].is_object(), "{reply}");
    assert_eq!(rig.fake.clicks(), ["Save"], "the words touch nothing");

    // The agent repeats under the new lease at once, with no word to go on: the controller looks again at every step and finds the element in the new window by what it is.
    let agent = attended::Asker::new("t1", attended::Caller::Agent);
    let done = rig.ask(&agent, json!({"v": 1, "op": "replay", "lease": new.lease, "window": new.window, "generation": new.generation}));
    assert_eq!(done["ok"], json!(true), "{done}");
    assert_eq!(done["evidence"], json!({"replayed": 1, "of": 1}));
    assert_eq!(rig.fake.clicks(), ["Save", "Save"]);
}
