//! The person's words through the spoken front that stands in the app (`attended_voice`) and the controller: the front asks, and the controller decides.

use super::fake::{Element, Fake};
use super::rig::Rig;
use super::{Adapter, Authority, Ended, Event, Heard, Mic, Pause, Signal};
use crate::screen::attended_voice;
use serde_json::{Value, json};
use std::sync::Arc;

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
