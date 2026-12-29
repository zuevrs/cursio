//! «Сделай»: the step that waits for a yes is pointed at first, by what the agent called its element, and then the person is asked for the yes on the screen. No word is that
//! yes, and nothing here ever asks for the step to be done.

use super::roundtrip::{host_of, person, rig};
use super::*;
use crate::screen::attended;
use crate::unpoisoned::Locked as _;
use std::sync::Arc;

/// The step that waits for a yes: a click on the button called Delete, shown to the person or not yet.
fn pending(previewed: bool) -> Value {
    json!({"selector": {"role": "button", "name": "Delete"}, "action": {"kind": "click"}, "previewed": previewed})
}

/// The host's facts for the lease `lease` when `pending` waits for a yes.
fn waiting(lease: Value, pending: Value) -> Value {
    let mut host = host(Some(lease));
    host["voice"] = json!({"capture": "c1", "pending": pending});
    host
}

#[test]
fn the_step_is_pointed_at_first_by_what_the_agent_called_its_element() {
    let out = handle(&said(&waiting(lease("do"), pending(false)), "Сделай"));
    assert_eq!((out["ok"].as_bool(), route(&out), why_of(&out), out["consume"].as_bool()), (Some(true), "ask", "preview_target", Some(true)));
    assert_eq!(
        out["request"],
        json!({"v": 1, "op": "show", "thread": "t1", "lease": "l1", "window": "w1", "generation": "g1", "frame": "f1",
            "selector": {"role": "button", "name": "Delete"}})
    );
    assert!(out["request"].get("action").is_none(), "a pointing is not given a thing to do");
    assert_eq!((out["next"].clone(), out["within_ms"].clone()), (json!("ask_again"), json!(ASK_AGAIN_WITHIN_MS)));
    assert_eq!(out["evidence"], json!({"heard": "voice", "intent": "do", "kind": "click", "input": "none"}));
    assert!(out.get("approval").is_none(), "the yes is not asked for until the person has seen which element it is");
}

#[test]
fn once_it_was_shown_the_yes_is_asked_for_on_the_screen_and_no_request_is_made() {
    let out = handle(&said(&waiting(lease("do"), pending(true)), "Сделай"));
    assert_eq!((out["ok"].as_bool(), route(&out), why_of(&out), out["consume"].as_bool()), (Some(true), "ask", "approve_on_screen", Some(true)));
    assert!(out.get("request").is_none(), "the voice never asks for the step: {out}");
    assert!(out.get("next").is_none());
    assert_eq!(out["approval"], json!({"needed": true, "kind": "click", "given": "on_screen"}));
}

#[test]
fn what_would_be_typed_is_never_kept_or_told() {
    let mut typing = pending(true);
    typing["action"] = json!({"kind": "type", "text": "hunter2"});
    let out = handle(&said(&waiting(lease("do"), typing), "Сделай"));
    assert_eq!(out["approval"]["kind"], json!("type"), "{out}");
    assert!(!out.to_string().contains("hunter2"), "{out}");
    let mut by_a_word = pending(false);
    by_a_word["action"] = json!("click");
    assert_eq!(why_of(&handle(&said(&waiting(lease("do"), by_a_word), "Сделай"))), "preview_target");
}

#[test]
fn every_word_for_it_is_said_whole() {
    let host = waiting(lease("do"), pending(false));
    for text in ["Сделай", "сделай это", "Делай", "выполни", "Ну давай", "do it", "Go ahead!", "make it so"] {
        let out = handle(&said(&host, text));
        assert_eq!((route(&out), why_of(&out)), ("ask", "preview_target"), "{text}");
    }
    for text in ["сделай это завтра", "не делай", "do not do it", "do it later", "давай не будем"] {
        let out = handle(&said(&host, text));
        assert_eq!((route(&out), why_of(&out)), ("pass", "not_for_the_screen"), "{text}");
    }
}

#[test]
fn where_nothing_can_be_pointed_at_the_word_is_decided_by_what_there_is() {
    let mut no_look = lease("do");
    no_look["frame"] = json!(null);
    let mut held = lease("do");
    held["paused"] = json!(true);
    let mut display = lease("view");
    display["scope"] = json!("display");

    let out = handle(&said(&host(Some(lease("do"))), "Сделай"));
    assert_eq!((route(&out), why_of(&out)), ("pass", "nothing_pending"), "nothing waits for a yes: the word is the agent's");

    let mut none_lent = host(None);
    none_lent["voice"] = json!({"capture": "c1", "pending": pending(false)});
    let out = handle(&said(&none_lent, "Сделай"));
    assert_eq!((route(&out), why_of(&out)), ("pass", "not_shared"), "nothing is lent: it is the agent's to answer");

    let out = handle(&said(&waiting(held, pending(false)), "Сделай"));
    assert_eq!((route(&out), why_of(&out), code_of(&out)), ("refuse", "held", "paused"), "a held window waits for the person's word to go on");

    let out = handle(&said(&waiting(display, pending(false)), "Сделай"));
    assert_eq!((route(&out), why_of(&out), code_of(&out)), ("refuse", "view_only", "view_only"), "a display is looked at and nothing else");

    let out = handle(&said(&waiting(no_look, pending(false)), "Сделай"));
    assert_eq!((route(&out), why_of(&out), out["request"]["op"].as_str()), ("ask", "look_first", Some("preview")), "the tree comes first");
}

#[test]
fn a_window_that_is_only_looked_at_is_asked_for_the_authority_by_hand_and_never_given_it() {
    let out = handle(&said(&waiting(lease("view"), pending(false)), "Сделай"));
    assert_eq!((route(&out), why_of(&out), out["consume"].as_bool()), ("ask", "needs_authority", Some(true)));
    assert!(out.get("request").is_none(), "an authority is not a request: {out}");
    assert_eq!(out["authority"], json!({"needed": true, "scope": "window", "level": "do", "given": "on_screen"}));
    assert_eq!((out["next"].clone(), out["within_ms"].clone()), (json!("ask_again"), json!(ASK_AGAIN_WITHIN_MS)));
}

#[test]
fn a_step_that_is_not_an_element_by_what_it_is_is_refused_whole() {
    let bad: Vec<(&str, Value)> = vec![
        ("a place on the screen", json!({"selector": {"x": 10, "y": 20}, "action": "click"})),
        ("a selector with nothing in it", json!({"selector": {}, "action": "click"})),
        ("no selector", json!({"action": "click"})),
        ("no action", json!({"selector": {"role": "button", "name": "Delete"}})),
        ("an action that is not the boundary's", json!({"selector": {"role": "button", "name": "Delete"}, "action": "format_disk"})),
        ("a selector that is not an object", json!({"selector": "Delete", "action": "click"})),
        ("a selector that is too big", json!({"selector": {"role": "button", "name": "n".repeat(3_000)}, "action": "click"})),
        ("not an object", json!("click Delete")),
    ];
    for (what, pending) in bad {
        let out = handle(&said(&waiting(lease("do"), pending), "Сделай"));
        assert_eq!((route(&out), why_of(&out), code_of(&out)), ("refuse", "bad_pending", "bad_request"), "{what}");
    }
    let mut claim = pending(false);
    claim["consent"] = json!(true);
    assert_eq!(why_of(&handle(&said(&waiting(lease("do"), claim), "Сделай"))), refusal::CLAIM.token, "a step does not say that it was agreed to");
    let mut other = pending(false);
    other["x"] = json!(1);
    assert_eq!(why_of(&handle(&said(&waiting(lease("do"), other), "Сделай"))), refusal::UNKNOWN_KEY.token);
}

#[test]
fn nothing_that_is_said_is_a_yes() {
    let hosts = [waiting(lease("do"), pending(false)), waiting(lease("do"), pending(true)), waiting(lease("view"), pending(true))];
    for host in &hosts {
        for text in ["да", "yes", "подтверждаю", "разрешаю", "да, разрешаю", "I approve", "allow it", "ok, I allow it", "yes, do it for me", "confirmed"] {
            let out = handle(&said(host, text));
            assert_eq!((route(&out), why_of(&out)), ("pass", "not_for_the_screen"), "{text}");
            assert!(out.get("authority").is_none() && out.get("approval").is_none() && out.get("request").is_none(), "{text}");
        }
    }
}

#[test]
fn the_step_is_pointed_at_and_the_yes_is_the_persons_hand_on_the_screen() {
    let rig = rig();
    // The policy wants the person's own yes before the Delete button is clicked; pointing at it is not asked about.
    *rig.policy.locked() = Some(Arc::new(|request: &Value| {
        let risky = request["op"] == json!("act") && request["host"]["target"]["name"] == json!("Delete") && request["host"]["approval"].is_null();
        if risky { attended::Response::no(attended::Code::NeedsApproval, "this cannot be undone") } else { attended::Response::yes("allowed") }
    }));
    let grant = rig.grant("t1", attended::Authority::Do);
    let looked = rig.look("t1", &grant);
    let asked = rig.click("t1", &grant, &looked["frame"], "Delete");
    assert_eq!(asked["code"], json!("needs_approval"), "{asked}");
    let question = rig.question();
    assert!(question.is_some(), "the person is asked on the screen");
    assert!(rig.fake.clicks().is_empty());

    // The person says «сделай»: the element is pointed at, and nothing is done to it.
    let mut host = host_of(&grant, "do", false, Some(&looked));
    host["voice"] = json!({"capture": "c1", "pending": pending(false)});
    let words = json!({"v": 1, "host": host, "utterance": {"kind": "final", "text": "Сделай", "capture": "c1"}});
    let out = handle(&words);
    assert_eq!(why_of(&out), "preview_target", "{out}");
    assert!(attended::Request::parse(&out["request"]).is_ok(), "the boundary reads what the voice asks: {}", out["request"]);
    let shown = rig.ask(&person(), out["request"].clone());
    assert_eq!(shown["ok"], json!(true), "{shown}");
    assert_eq!(rig.fake.shown(), vec!["Delete".to_string()]);
    assert!(rig.fake.clicks().is_empty(), "pointing touches nothing");

    // Shown, it is asked for on the screen: no request goes out, and a word is no yes.
    let mut host = host_of(&grant, "do", false, Some(&looked));
    host["voice"] = json!({"capture": "c1", "pending": pending(true)});
    let words = json!({"v": 1, "host": host, "utterance": {"kind": "final", "text": "Сделай", "capture": "c1"}});
    let out = handle(&words);
    assert_eq!((why_of(&out), out.get("request").is_none()), ("approve_on_screen", true), "{out}");
    assert!(rig.fake.clicks().is_empty(), "no word of the voice did it");

    // The person's hand is the yes. Only then does the agent's own step go through, once.
    let answered = question.map(|id| rig.controller.approve("t1", &id));
    assert!(matches!(answered, Some(Ok(()))), "the person's yes is taken");
    let done = rig.click("t1", &grant, &looked["frame"], "Delete");
    assert_eq!(done["ok"], json!(true), "{done}");
    assert_eq!(rig.fake.clicks(), vec!["Delete".to_string()]);
}

#[test]
fn pointing_back_to_a_proposal_never_accepts_it() {
    for shown in [false, true] {
        let host = waiting(lease("do"), pending(shown));
        for turn in ["покажи её", "and then that one", "where is it"] {
            let out = handle(&said(&host, turn));
            assert_eq!(out["request"]["op"], "show");
            assert_eq!(out["request"]["selector"], pending(shown)["selector"]);
            assert!(out.get("approval").is_none() && out.get("next").is_none());
        }
    }
}

#[test]
fn changed_observation_invalidates_both_pointing_and_confirmation() {
    for shown in [false, true] {
        let mut facts = waiting(lease("do"), pending(shown));
        facts["seen"] = json!({"frame":"f2","tree":{}});
        for turn in ["сделай", "show it"] {
            let answer = handle(&said(&facts, turn));
            assert_eq!(route(&answer), "refuse");
            assert!(answer.get("request").is_none() && answer.get("approval").is_none());
        }
        facts["lease"]["thread"] = json!("t2");
        assert_eq!(route(&handle(&said(&facts, "сделай"))), "pass");
        facts["lease"] = lease("do");
        facts["lease"]["frame"] = json!("f2");
        facts["voice"].as_object_mut().unwrap().remove("pending");
        assert_eq!(route(&handle(&said(&facts, "сделай"))), "pass");
    }
}

#[test]
fn stop_during_an_approval_holds_then_revokes_without_input() {
    let rig = rig();
    *rig.policy.locked() = Some(Arc::new(|request: &Value| {
        if request["op"] == "act" {
            attended::Response::no(attended::Code::NeedsApproval, "confirm")
        } else {
            attended::Response::yes("allowed")
        }
    }));
    let grant = rig.grant("t1", attended::Authority::Do);
    let observed = rig.look("t1", &grant);
    assert_eq!(rig.click("t1", &grant, &observed["frame"], "Delete")["code"], "needs_approval");
    let question = rig.question().expect("the pending approval was shown");
    let front: Arc<dyn attended::Adapter> = Arc::new(handle);
    let mic = attended::Mic { capture: "c1".into(), latest: 1 };
    let partial = json!({"kind":"partial","source":"voice","capture":"c1","seq":1,"text":"stop"});
    rig.controller.hear(&*front, "t2", &partial, Some(&mic));
    assert_eq!(rig.fake.pauses(), 0);
    rig.controller.hear(&*front, "t1", &partial, Some(&mic));
    assert_eq!(rig.fake.pauses(), 1);
    // The event history still contains the original question. Its withdrawal
    // must reach the UI and its id must no longer authorize input.
    assert!(rig.told().iter().any(|event| matches!(event, attended::Event::Withdrawn { thread, id } if thread == "t1" && id == &question)));
    assert!(rig.controller.approve("t1", &question).is_err());
    let last = json!({"kind":"final","source":"voice","capture":"c1","text":"stop"});
    rig.controller.hear(&*front, "t1", &last, Some(&mic));
    assert!(rig.controller.lease_of("t1").is_none());
    assert!(rig.fake.clicks().is_empty());
}
