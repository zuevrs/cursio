//! The person's words through the spoken front that stands in the app (`attended_voice`) and the controller: the front asks, and the controller decides.

use super::fake::{Element, Fake};
use super::rig::Rig;
use super::{Adapter, Authority, Ended, Event, Heard, Mic, Pause, Scope, Signal};
use crate::screen::attended_voice;
use crate::unpoisoned::Locked as _;
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};

const THREAD: &str = "thread-1";

fn front() -> Arc<dyn Adapter> {
    Arc::new(attended_voice::handle)
}

/// Words typed where the microphone would have been.
fn typed(text: &str) -> Value {
    json!({ "kind": "final", "source": "typed", "text": text })
}

fn hear(rig: &Rig, words: &str) -> Heard {
    rig.controller.hear(&*front(), THREAD, &typed(words), None)
}

fn with_an_error() -> Rig {
    Rig::over(Fake::new("Fixture").with_element(Element::new("alert", "Build failed: 3 errors")))
}

fn count(rig: &Rig, is: fn(&Event) -> bool) -> usize {
    rig.told().iter().filter(|event| is(event)).count()
}

fn looks(rig: &Rig) -> usize {
    count(rig, |event| matches!(event, Event::Looked { .. }))
}

fn done(heard: &Heard) -> bool {
    matches!(heard, Heard::Asked { consume: true, reply } if reply["ok"] == true)
}

#[test]
fn the_stop_word_takes_the_lease_back_as_the_persons_own() {
    let rig = Rig::new();
    for words in ["stop", "Стоп!"] {
        let grant = rig.grant_for(THREAD, Authority::Do, 600_000);
        let heard = hear(&rig, words);
        assert!(done(&heard), "{heard:?}");
        assert_eq!(rig.controller.lease_of(THREAD), None);
        assert_eq!(rig.look(THREAD, &grant)["code"], "revoked");
    }
    assert_eq!(count(&rig, |event| matches!(event, Event::Ended { why: Ended::Stopped, .. })), 2);
    assert_eq!(rig.fake.stops(), 2, "the window's backend dropped what it had queued, each time");
}

#[test]
fn the_error_is_pointed_at_in_the_tree_the_agent_was_given_and_its_frame_stays_good() {
    let rig = with_an_error();
    let grant = rig.grant_for(THREAD, Authority::Do, 600_000);
    let seen = rig.look(THREAD, &grant);
    let before = looks(&rig);
    let heard = hear(&rig, "show me the error");
    assert!(done(&heard), "{heard:?}");
    assert_eq!(rig.fake.shown(), ["Build failed: 3 errors"]);
    assert!(rig.fake.clicks().is_empty(), "a word points and does not touch");
    assert_eq!(looks(&rig), before, "no look of its own: the tree that the agent read is what the words are found in");
    let pointed = rig.told().iter().any(|event| matches!(event, Event::Pointed { target, .. } if target.name == "Build failed: 3 errors"));
    assert!(pointed, "{:?}", rig.told());
    assert_eq!(rig.click(THREAD, &grant, &seen["frame"], "Save")["ok"], true, "the frame that the agent holds is still the screen");
}

#[test]
fn with_nothing_seen_the_window_is_looked_at_first_and_then_the_error_is_pointed_at() {
    let rig = with_an_error();
    rig.grant_for(THREAD, Authority::Do, 600_000);
    let heard = hear(&rig, "where is the error");
    assert!(done(&heard), "{heard:?}");
    assert_eq!(looks(&rig), 1, "one look, the person's own");
    assert_eq!(rig.fake.shown(), ["Build failed: 3 errors"]);
    // The look is what the next words are found in.
    let again = hear(&rig, "highlight the error");
    assert!(done(&again), "{again:?}");
    assert_eq!(looks(&rig), 1);
    assert_eq!(rig.fake.shown().len(), 2);
}

#[test]
fn words_for_the_agent_hold_the_lease_back_and_a_partial_or_no_lease_changes_nothing() {
    let rig = Rig::new();
    rig.open(THREAD);
    assert_eq!(hear(&rig, "stop"), Heard::Pass, "with nothing lent, the word is the agent's");
    assert!(rig.told().is_empty());

    let grant = rig.grant_for(THREAD, Authority::Do, 600_000);
    let mic = Mic { capture: "c1".to_string(), latest: 1 };
    let partial = json!({ "kind": "partial", "source": "voice", "text": "stop", "capture": "c1", "seq": 1 });
    assert_eq!(rig.controller.hear(&*front(), THREAD, &partial, Some(&mic)), Heard::Ignore);
    let old = json!({ "kind": "final", "source": "voice", "text": "stop", "capture": "c0" });
    assert_eq!(rig.controller.hear(&*front(), THREAD, &old, Some(&mic)), Heard::Ignore);
    assert_eq!(rig.look(THREAD, &grant)["ok"], true, "what may still change, and what is old, is no command");

    assert_eq!(hear(&rig, "what is that button for"), Heard::Pass);
    assert!(rig.told().iter().any(|event| matches!(event, Event::Held { why: Pause::Question, .. })));
    assert_eq!(rig.look(THREAD, &grant)["code"], "paused", "the person is talking to the agent, so it waits");
    assert_eq!(hear(&rig, "and the other one"), Heard::Pass);
    assert_eq!(count(&rig, |event| matches!(event, Event::Held { .. })), 1, "held back once");
    assert_eq!(rig.fake.pauses(), 1);
}

#[test]
fn a_lease_held_back_is_not_pointed_with_words_and_is_still_stopped_by_them() {
    let rig = with_an_error();
    let grant = rig.grant_for(THREAD, Authority::Do, 600_000);
    rig.look(THREAD, &grant);
    rig.controller.signal(Signal::ManualInput);
    let heard = hear(&rig, "show the error");
    assert!(matches!(&heard, Heard::Refused { code, .. } if code == "paused"), "{heard:?}");
    assert!(rig.fake.shown().is_empty());
    assert!(done(&hear(&rig, "stop")), "stopping only takes power away");
    assert_eq!(rig.controller.lease_of(THREAD), None);
}

#[test]
fn a_front_that_asks_for_more_than_a_word_may_is_not_obeyed_and_one_that_fails_is_no_word() {
    let rig = with_an_error();
    let grant = rig.grant_for(THREAD, Authority::Do, 600_000);
    let frame = rig.look(THREAD, &grant)["frame"].clone();
    let asking = |request: Value| {
        move |_: &Value| json!({ "v": 1, "ok": true, "reason": "asked", "route": "ask", "why": "asked", "consume": true, "request": request })
    };
    let own = |op: &str| {
        json!({
            "v": 1, "op": op, "thread": THREAD, "lease": grant.lease, "window": grant.window, "generation": grant.generation, "frame": frame,
            "selector": { "role": "button", "name": "Save" }, "action": "click", "recipe": [{ "selector": { "name": "Save" }, "action": "click" }],
        })
    };
    for op in ["act", "replay"] {
        let heard = rig.controller.hear(&asking(own(op)), THREAD, &typed("x"), None);
        assert!(matches!(&heard, Heard::Refused { code, .. } if code == "denied"), "{op}: {heard:?}");
    }
    assert!(rig.fake.clicks().is_empty(), "no word works a window, whatever the front says");

    // A request in another Thread's name is no likelier to be taken from a front than from an agent.
    rig.open("thread-2");
    let other = json!({
        "v": 1, "op": "show", "thread": "thread-2", "lease": grant.lease, "window": grant.window, "generation": grant.generation, "frame": frame,
        "selector": { "role": "button", "name": "Save" },
    });
    let heard = rig.controller.hear(&asking(other), THREAD, &typed("x"), None);
    assert!(matches!(&heard, Heard::Asked { reply, .. } if reply["code"] == "wrong_thread"), "{heard:?}");
    assert!(rig.fake.shown().is_empty());

    // A front that falls, or answers what it should not, is no word for the screen: the words are the agent's.
    let broken: [Arc<dyn Adapter>; 3] = [
        Arc::new(|_: &Value| -> Value { panic!("the front fell") }),
        Arc::new(|_: &Value| json!("nonsense")),
        Arc::new(|_: &Value| json!({ "v": 1, "ok": true, "route": "something else" })),
    ];
    for front in broken {
        assert_eq!(rig.controller.hear(&*front, THREAD, &typed("stop"), None), Heard::Pass);
    }
    assert!(rig.controller.lease_of(THREAD).is_some(), "nothing was stopped by a front that could not say so");
}

/// What the person's words were told to wait for, when they asked nothing of the controller.
fn needs(heard: &Heard) -> Value {
    match heard {
        Heard::Asked { consume: true, reply } if reply["ok"] == true => reply["evidence"]["needs"].clone(),
        other => panic!("the words were to wait for the person: {other:?}"),
    }
}

#[test]
fn a_repeat_asks_for_the_authority_to_work_first_and_a_word_never_gives_it() {
    let rig = Rig::new();
    let grant = rig.grant_for(THREAD, Authority::Do, 600_000);
    let frame = rig.look(THREAD, &grant)["frame"].clone();
    assert_eq!(rig.click(THREAD, &grant, &frame, "Save")["ok"], true);
    // With the authority the words are the agent's, which repeats under its own lease: they go on to it, the lease is left as it is, and no word repeats anything.
    let heard = hear(&rig, "repeat it yourself");
    assert!(matches!(heard, Heard::Pass | Heard::Asked { consume: false, .. }), "{heard:?}");
    assert_eq!(rig.fake.pauses(), 0, "the person sent the agent on, and did not talk to it");
    assert_eq!(rig.fake.clicks(), ["Save"]);

    for (what, lent) in [("nothing is lent", None), ("only looking is lent", Some(Authority::View))] {
        rig.controller.signal(Signal::Stop);
        if let Some(authority) = lent {
            rig.controller.grant(THREAD, "w1", Scope::Window, authority, 600_000).expect("a lease only to look");
        }
        let before = rig.controller.state(THREAD);
        let heard = hear(&rig, "replay on the new build");
        let wanted = needs(&heard);
        assert_eq!(wanted["authority"], json!({ "needed": true, "scope": "window", "level": "do", "given": "on_screen" }), "{what}");
        assert_eq!(wanted["within_ms"], attended_voice::ASK_AGAIN_WITHIN_MS, "{what}");
        assert!(wanted.get("approval").is_none(), "{what}");
        assert_eq!(rig.controller.state(THREAD), before, "{what}: asking is not doing");
        assert_eq!(rig.fake.clicks(), ["Save"], "{what}: nothing was worked");
    }
    assert!(rig.controller.lease_of(THREAD).is_some(), "the lease for looking is what it was");
}

#[test]
fn with_nothing_kept_a_repeat_is_the_agents_to_say_and_holds_nothing() {
    let rig = Rig::new();
    rig.grant_for(THREAD, Authority::Do, 600_000);
    assert_eq!(hear(&rig, "repeat it yourself"), Heard::Pass);
    assert_eq!(rig.fake.pauses(), 0);
    // A missing target needs clarification in the same Thread. It must
    // never fall through to the agent as another instruction.
    assert!(matches!(hear(&rig, "show me the error"), Heard::Asked { consume: true, reply } if reply["ok"] == true));
    assert!(rig.fake.clicks().is_empty() && rig.fake.typed().is_empty());
    assert_eq!(hear(&rig, "continue"), Heard::Pass, "nothing was held, so the word to go on is the agent's");
    assert_eq!(rig.fake.pauses(), 0, "none of these is talk");
    assert_eq!(hear(&rig, "why did you click that"), Heard::Pass);
    assert_eq!(rig.fake.pauses(), 1, "this is");
}

#[test]
fn a_word_is_never_the_yes_to_a_step_and_is_told_where_it_is_said() {
    let rig = Rig::new();
    rig.needs_approval_for(&["Delete"]);
    let grant = rig.grant_for(THREAD, Authority::Do, 600_000);
    let frame = rig.look(THREAD, &grant)["frame"].clone();
    assert_eq!(hear(&rig, "do it"), Heard::Pass, "no step waits for a yes: the words are the agent's");
    assert_eq!(rig.fake.pauses(), 0);

    let asked = rig.click(THREAD, &grant, &frame, "Delete");
    assert_eq!(asked["code"], "needs_approval", "{asked}");
    let wanted = needs(&hear(&rig, "do it"));
    assert_eq!(wanted["approval"], json!({ "needed": true, "kind": "click", "given": "on_screen" }));
    assert!(wanted.get("authority").is_none());
    assert!(rig.fake.clicks().is_empty(), "the word was heard and nothing was done");
    assert_eq!(rig.click(THREAD, &grant, &frame, "Delete")["code"], "needs_approval", "a word is not a yes");
    assert_eq!(rig.fake.pauses(), 0);

    // The person's hand on the screen is.
    let question = rig.question().expect("the person was asked");
    rig.controller.approve(THREAD, &question).expect("the person's yes is taken");
    assert_eq!(rig.click(THREAD, &grant, &frame, "Delete")["ok"], true);
    assert_eq!(rig.fake.clicks(), ["Delete"]);
}

#[test]
fn the_front_is_told_what_only_the_controller_knows_and_a_long_name_is_cut() {
    let long = "N".repeat(150);
    let rig = Rig::over(Fake::new("Fixture").with_element(Element::new("button", &long)));
    rig.needs_approval_for(&[long.as_str()]);
    let told = Arc::new(Mutex::new(Vec::new()));
    let front = {
        let told = told.clone();
        move |request: &Value| {
            told.locked().push(request["host"].clone());
            json!({ "v": 1, "ok": true, "reason": "x", "route": "pass", "why": "not_shared", "consume": false })
        }
    };
    let mic = Mic { capture: "c1".to_string(), latest: 3 };
    let heard = |rig: &Rig| rig.controller.hear(&front, THREAD, &typed("x"), Some(&mic));

    rig.open(THREAD);
    heard(&rig);
    let nothing = told.locked().pop().expect("asked");
    assert_eq!((nothing["thread"].clone(), nothing["caller"].clone(), nothing["voice"].clone()), (json!(THREAD), json!("person"), json!({ "capture": "c1", "latest": 3, "can_replay": false })));
    assert!(nothing.get("lease").is_none() && nothing.get("seen").is_none() && nothing.get("target").is_none(), "{nothing}");

    let grant = rig.controller.grant(THREAD, "w1", Scope::Window, Authority::Do, 600_000).expect("lent");
    let seen = rig.look(THREAD, &grant);
    heard(&rig);
    let held = told.locked().pop().expect("asked");
    assert_eq!(held["lease"]["id"], grant.lease);
    assert_eq!(held["seen"], json!({ "frame": seen["frame"], "tree": seen["tree"] }), "what the agent was given, and no look of its own");
    assert!(held["voice"].get("pending").is_none(), "{held}");

    assert_eq!(rig.click(THREAD, &grant, &seen["frame"], &long)["code"], "needs_approval");
    heard(&rig);
    let waiting = told.locked().pop().expect("asked")["voice"]["pending"].clone();
    assert_eq!(waiting["action"], "click");
    assert_eq!(waiting["previewed"], true);
    assert_eq!(waiting["selector"]["role"], "button");
    assert_eq!(waiting["selector"]["name"].as_str().map(|name| name.chars().count()), Some(100), "{waiting}");
}

#[test]
fn a_stop_is_not_lost_to_a_fact_that_is_only_a_help() {
    let rig = Rig::new();
    let grant = rig.grant_for(THREAD, Authority::Do, 600_000);
    rig.look(THREAD, &grant);
    let stop = json!({ "v": 1, "op": "stop", "thread": THREAD, "lease": grant.lease });
    let strict = move |request: &Value| {
        let helps = request["host"]["seen"].is_object() || request["host"]["voice"]["can_replay"].is_boolean();
        if helps {
            json!({ "v": 1, "ok": false, "code": "bad_request", "reason": "a fact that is not known", "route": "refuse", "why": "bad_host", "consume": false })
        } else {
            json!({ "v": 1, "ok": true, "reason": "stop", "route": "ask", "why": "stop", "consume": true, "request": stop })
        }
    };
    let heard = rig.controller.hear(&strict, THREAD, &typed("stop"), None);
    assert!(done(&heard), "{heard:?}");
    assert_eq!(rig.controller.lease_of(THREAD), None);

    // A front that refuses the plain facts as well is believed: nothing is done.
    let rig = Rig::new();
    rig.grant_for(THREAD, Authority::Do, 600_000);
    let refusing = |_: &Value| json!({ "v": 1, "ok": false, "code": "bad_request", "reason": "no", "route": "refuse", "why": "bad_host", "consume": false });
    let heard = rig.controller.hear(&refusing, THREAD, &typed("stop"), None);
    assert!(matches!(&heard, Heard::Refused { code, .. } if code == "bad_request"), "{heard:?}");
    assert!(rig.controller.lease_of(THREAD).is_some());
}
