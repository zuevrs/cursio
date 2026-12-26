//! Speaking over the agent at work: the first words that cannot be a command hold the window back at once (the controller holds a lease back for words that are for the agent),
//! words that are old hold nothing, and only the person's own word lets a held window go on, or takes it back.

use super::roundtrip::{host_of, person, rig};
use super::*;
use crate::screen::attended;
use std::sync::Arc;

/// The host's facts when the agent is working the window now: a lease for work, and the microphone at the opening `c1` with its newest partial at `latest`.
fn at_work(latest: u32) -> Value {
    let mut host = host(Some(lease("do")));
    host["voice"] = json!({"capture": "c1", "latest": latest, "working": true});
    host
}

/// The facts of the same Thread when the lease is held back.
fn held() -> Value {
    let mut host = at_work(0);
    host["lease"]["paused"] = json!(true);
    host
}

/// Partial words of the opening `c1`, at the place `seq` of its talk.
fn partial_words(host: &Value, seq: u32, text: &str) -> Value {
    json!({"v": 1, "host": host, "utterance": {"kind": "partial", "text": text, "capture": "c1", "seq": seq}})
}

#[test]
fn the_first_words_that_cannot_be_a_command_hold_the_window_back_and_are_for_the_agent() {
    let out = handle(&partial_words(&at_work(1), 1, "подожди"));
    assert_eq!((out["ok"].as_bool(), route(&out), why_of(&out), out["consume"].as_bool()), (Some(true), "pass", "talking_over", Some(false)));
    assert!(out.get("request").is_none() && out.get("next").is_none() && out.get("authority").is_none() && out.get("approval").is_none(), "{out}");
}

#[test]
fn only_a_window_that_is_being_worked_is_held_back() {
    let mut not_working = at_work(1);
    not_working["voice"]["working"] = json!(false);
    let mut viewing = at_work(1);
    viewing["lease"]["authority"] = json!("view");
    let mut held_already = at_work(1);
    held_already["lease"]["paused"] = json!(true);
    let mut display = at_work(1);
    display["lease"]["scope"] = json!("display");
    let mut nothing_lent = at_work(1);
    if let Some(object) = nothing_lent.as_object_mut() {
        object.remove("lease");
    }
    for (what, host) in [
        ("the agent is not working it", not_working),
        ("it is only looked at", viewing),
        ("it is held back already", held_already),
        ("it is a display", display),
        ("nothing is lent", nothing_lent),
    ] {
        let out = handle(&partial_words(&host, 1, "подожди"));
        assert_eq!((route(&out), why_of(&out)), ("ignore", "partial_words"), "{what}");
        assert!(out.get("request").is_none(), "{what}");
    }
}

#[test]
fn a_silence_or_a_noise_is_not_speech() {
    for text in ["", "  ", "...", "-", "?!"] {
        let out = handle(&partial_words(&at_work(1), 1, text));
        assert_eq!(route(&out), "ignore", "{text:?}");
    }
}

#[test]
fn command_prefixes_wait_but_complete_interruptions_hold_active_input() {
    for text in ["с", "сто", "стоп пожал", "ну", "ну покажи", "а", "э-э", "а покажи", "uh", "покаж", "покажи", "покажи ошиб", "show me", "продол", "повтори", "повтори в нов", "do", "go a"] {
        let out = handle(&partial_words(&at_work(1), 1, text));
        assert_eq!((route(&out), why_of(&out)), ("ignore", "partial_words"), "{text}");
    }
    for text in ["стоп", "стоп стоп стоп", "подожди", "а почему", "не", "нет не туда", "wait why", "покажи мне что", "стоп стоп а почему", "stopping now", "угу"] {
        let out = handle(&partial_words(&at_work(1), 1, text));
        assert_eq!((route(&out), why_of(&out)), ("pass", "talking_over"), "{text}");
    }
}

#[test]
fn where_the_host_does_not_say_whether_the_agent_works_the_window_a_person_who_speaks_holds_it() {
    let mut unknown = at_work(1);
    unknown["voice"] = json!({"capture": "c1", "latest": 1});
    assert_eq!(why_of(&handle(&partial_words(&unknown, 1, "подожди"))), "talking_over");
    let mut idle = at_work(1);
    idle["voice"]["working"] = json!(false);
    assert_eq!(why_of(&handle(&partial_words(&idle, 1, "подожди"))), "partial_words", "the host says that nothing is being done");
}

#[test]
fn final_words_that_are_not_a_command_are_the_agents_and_the_controller_holds_the_lease_for_them() {
    for text in ["подожди, а почему ты нажал туда?", "нет, не туда", "wait, not that one"] {
        let out = handle(&said(&at_work(0), text));
        assert_eq!((route(&out), why_of(&out), out["consume"].as_bool()), ("pass", "not_for_the_screen", Some(false)), "{text}");
    }
    // A command is that command, and holds nothing besides.
    for (text, why) in [("стоп", "stop"), ("покажи ошибку", "look_first")] {
        assert_eq!(why_of(&handle(&said(&at_work(0), text))), why, "{text}");
    }
}

#[test]
fn partial_words_that_are_old_or_of_another_opening_hold_nothing() {
    // The place 2 is older than the newest one the host has.
    let older = handle(&partial_words(&at_work(3), 2, "подожди"));
    assert_eq!((route(&older), why_of(&older)), ("ignore", "stale"));

    // The microphone was opened again: these words are of the one before.
    let mut other = at_work(3);
    other["voice"]["capture"] = json!("c2");
    let out = handle(&partial_words(&other, 3, "подожди"));
    assert_eq!((route(&out), why_of(&out)), ("ignore", "stale"));

    // Held up for two seconds on the host's clock, where a partial is good for a second and a half.
    let mut late = partial_words(&at_work(3), 3, "подожди");
    late["utterance"]["at_ms"] = json!(8_000);
    late["host"]["now_ms"] = json!(10_000);
    assert_eq!(why_of(&handle(&late)), "stale");
    late["host"]["now_ms"] = json!(9_000);
    assert_eq!(why_of(&handle(&late)), "talking_over");

    // The newest words of this opening hold it.
    assert_eq!(why_of(&handle(&partial_words(&at_work(3), 3, "подожди"))), "talking_over");
}

#[test]
fn what_the_person_says_next_goes_to_the_agent_and_leaves_the_window_held_back() {
    for text in ["а почему ты нажал туда?", "ладно", "угу", "нет, не это", "wait, why did you click that?"] {
        let out = handle(&said(&held(), text));
        assert_eq!((route(&out), why_of(&out), out["consume"].as_bool()), ("pass", "not_for_the_screen", Some(false)), "{text}");
    }
}

#[test]
fn only_the_persons_word_lets_a_held_window_go_on() {
    for text in ["продолжай", "Продолжай!", "поехали", "давай дальше", "continue", "Resume.", "carry on", "okay, keep going"] {
        let out = handle(&said(&held(), text));
        assert_eq!((route(&out), why_of(&out), out["consume"].as_bool()), ("ask", "resume", Some(true)), "{text}");
        assert_eq!(out["request"], json!({"v": 1, "op": "resume", "thread": "t1", "lease": "l1"}), "{text}");
    }
    // What is not that word is the agent's, and the window stays held.
    for text in ["не продолжай", "do not continue", "продолжай без меня", "продолжай, но сначала скажи что ты делал"] {
        let out = handle(&said(&held(), text));
        assert_eq!((route(&out), why_of(&out)), ("pass", "not_for_the_screen"), "{text}");
    }
    // Partial words never let it go on.
    let out = handle(&partial_words(&held(), 1, "продолжай"));
    assert_eq!((route(&out), why_of(&out)), ("ignore", "partial_words"));
    // The voice of an agent or of a bot is not the person's.
    for caller in ["agent", "bot"] {
        let mut request = said(&held(), "продолжай");
        request["host"]["caller"] = json!(caller);
        assert_eq!(code_of(&handle(&request)), "needs_person", "{caller}");
    }
}

#[test]
fn where_nothing_is_held_the_word_to_go_on_is_the_agents() {
    for (what, host) in [("it is being worked", at_work(0)), ("nothing is lent", host(None)), ("it is only looked at", host(Some(lease("view"))))] {
        let out = handle(&said(&host, "продолжай"));
        assert_eq!((route(&out), why_of(&out), out["consume"].as_bool()), ("pass", "not_held", Some(false)), "{what}");
        assert!(out.get("request").is_none(), "{what}");
    }
}

#[test]
fn stop_is_the_persons_word_whether_the_window_is_held_or_not() {
    for (what, host) in [("held", held()), ("worked", at_work(0))] {
        let out = handle(&said(&host, "стоп"));
        assert_eq!((route(&out), why_of(&out)), ("ask", "stop"), "{what}");
        assert_eq!(out["request"], json!({"v": 1, "op": "stop", "thread": "t1", "lease": "l1"}), "{what}");
    }
}

#[test]
fn speaking_over_the_agent_holds_the_window_and_only_the_persons_word_lets_it_go_on() {
    let rig = rig();
    let grant = rig.grant("t1", attended::Authority::Do);
    let looked = rig.look("t1", &grant);
    let front: Arc<dyn attended::Adapter> = Arc::new(handle);

    // The person starts to speak: the controller holds the window back at once, as a question, and the backend drops what it had queued.
    let mic = attended::Mic { capture: "c1".to_string(), latest: 1 };
    let partial = json!({"kind": "partial", "source": "voice", "text": "подожди", "capture": "c1", "seq": 1});
    assert_eq!(rig.controller.hear(&*front, "t1", &partial, Some(&mic)), attended::Heard::Pass);
    assert_eq!(rig.fake.pauses(), 1);
    assert!(rig.told().iter().any(|event| matches!(event, attended::Event::Held { thread, why, .. } if thread == "t1" && *why == attended::Pause::Question)), "the window was told");

    // The agent cannot work it, and cannot let itself go on.
    let refused = rig.click("t1", &grant, &looked["frame"], "Save");
    assert_eq!((refused["ok"].clone(), refused["code"].clone()), (json!(false), json!("paused")), "{refused}");
    let own = rig.ask(&attended::Asker::new("t1", attended::Caller::Agent), json!({"v": 1, "op": "resume", "lease": grant.lease}));
    assert_eq!(own["code"], json!("needs_person"), "{own}");
    // More words of the same talk, and the last of them, hold it no further.
    let last = json!({"kind": "final", "source": "voice", "text": "подожди, не туда", "capture": "c1"});
    assert_eq!(rig.controller.hear(&*front, "t1", &last, Some(&mic)), attended::Heard::Pass);
    assert_eq!(rig.fake.pauses(), 1, "held back once");

    // The person's word lets it go on, and the screen has to be looked at again before anything is done.
    let go_on = json!({"kind": "final", "source": "typed", "text": "продолжай"});
    match rig.controller.hear(&*front, "t1", &go_on, None) {
        attended::Heard::Asked { consume: true, reply } => assert_eq!(reply["ok"], json!(true), "{reply}"),
        other => panic!("the word to go on is the person's request: {other:?}"),
    }
    assert_eq!(rig.fake.resumes(), 1);
    let old = rig.click("t1", &grant, &looked["frame"], "Save");
    assert_eq!(old["code"], json!("stale"), "{old}");
    assert!(rig.fake.clicks().is_empty());
}

#[test]
fn stop_takes_the_lease_back_even_when_it_is_held() {
    let rig = rig();
    let grant = rig.grant("t1", attended::Authority::Do);
    let held = rig.ask(&attended::Asker::new("t1", attended::Caller::Agent), json!({"v": 1, "op": "pause", "lease": grant.lease}));
    assert_eq!(held["ok"], json!(true), "{held}");
    let out = handle(&said(&host_of(&grant, "do", true, None), "стоп"));
    assert_eq!((route(&out), why_of(&out)), ("ask", "stop"), "{out}");
    let stopped = rig.ask(&person(), out["request"].clone());
    assert_eq!(stopped["ok"], json!(true), "{stopped}");
    assert_eq!(rig.controller.lease_of("t1"), None);
    assert_eq!(rig.fake.stops(), 1);
}

#[test]
fn active_stop_holds_once_before_final_revocation() {
    let mut facts = at_work(2);
    for turn in ["stop", "стоп"] {
        assert_eq!(why_of(&handle(&partial_words(&facts, 1, turn))), "stale");
        let answer = handle(&partial_words(&facts, 2, turn));
        assert_eq!(why_of(&answer), "talking_over");
        assert!(answer.get("request").is_none());
        assert_eq!(route(&handle(&partial_words(&held(), 3, turn))), "ignore");
        assert_eq!(handle(&said(&held(), turn))["request"]["op"], "stop");
    }
    facts["lease"]["thread"] = json!("t2");
    assert_eq!(route(&handle(&partial_words(&facts, 2, "stop"))), "ignore");
}
