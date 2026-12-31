//! Who may ask: a Thread that was bound by the host, a person at it, and nothing that the agent says about itself.

use super::super::{Attended, Origin};
use super::kit::{GENERATION, LEASE, Rig, THREAD, WINDOW, held, initialize};
use serde_json::{Value, json};

fn preview(thread: &str) -> Value {
    json!({ "v": 1, "op": "preview", "thread": thread, "lease": LEASE, "window": WINDOW, "generation": GENERATION })
}

fn code(answer: &Value) -> &str {
    answer["evidence"]["code"].as_str().unwrap_or("")
}

#[test]
fn an_adapter_with_no_core_refuses_every_ask() {
    let attended = Attended::new();
    let bound = attended.bind(THREAD, "codex", &initialize(true), Origin::Person);
    assert!(bound.is_ok());
    for op in ["preview", "resume", "pause", "stop"] {
        let mut ask = preview(THREAD);
        ask["op"] = json!(op);
        let said = attended.handle(&ask);
        assert_eq!((said["ok"].clone(), code(&said)), (json!(false), "unwired"), "{op}");
    }
    let said = attended.handle(&json!({ "v": 1, "op": "replay", "thread": THREAD, "lease": LEASE, "window": WINDOW, "generation": GENERATION }));
    assert_eq!(said["ok"], false, "and a recipe of nothing is none");
}

#[test]
fn a_thread_that_was_not_bound_is_refused_but_a_stop_for_it_goes_through() {
    let rig = Rig::new();
    let said = rig.attended.handle(&preview("another-thread"));
    assert_eq!((said["ok"].clone(), code(&said)), (json!(false), "unbound"));
    assert!(rig.desk.asked("preview").is_empty(), "the core was not asked");
    let stopped = rig.attended.handle(&json!({ "v": 1, "op": "stop", "thread": "another-thread" }));
    assert_eq!(stopped["ok"], true, "{stopped}");
    assert_eq!(rig.desk.asked("stop").len(), 1);
}

#[test]
fn a_bot_may_look_and_prepare_and_never_point_act_or_go_on() {
    let rig = Rig::of(Origin::Bot, true);
    let (frame, _) = rig.look();
    for (op, extra) in [("show", json!({})), ("act", json!({ "action": { "kind": "press" } })), ("resume", json!({}))] {
        let mut ask = json!({ "op": op, "frame": frame, "selector": { "role": "button", "name": "Save" } });
        if op == "resume" {
            ask = json!({ "op": "resume" });
        }
        if let (Some(into), Some(from)) = (ask.as_object_mut(), extra.as_object()) {
            into.extend(from.clone());
        }
        let said = rig.call(ask);
        assert_eq!((said["ok"].clone(), code(&said)), (json!(false), "bot"), "{op}");
    }
    assert!(rig.desk.asked("show").is_empty() && rig.desk.asked("act").is_empty() && rig.desk.asked("resume").is_empty());
    assert_eq!(rig.desk.presses(), 0);
    let recipe = rig.call(json!({ "op": "replay" }));
    assert_eq!(code(&recipe), "nothing_done", "a bot may ask for a recipe: what stops it is that there is nothing in it, and not that it is a bot");
}

#[test]
fn nothing_an_agent_says_can_name_its_thread_its_lease_or_say_it_was_allowed() {
    let rig = Rig::new();
    for key in ["thread", "lease", "window", "generation", "v"] {
        let (said, was_error) = rig.call_error(json!({ "op": "preview", (key): "x" }));
        assert!(was_error, "{key}");
        assert_eq!(code(&said), "host_key", "{key}: {said}");
    }
    for claim in ["approved", "consent", "origin", "bot", "trusted"] {
        let (said, was_error) = rig.call_error(json!({ "op": "preview", (claim): true }));
        assert!(was_error && code(&said) == "unknown_key", "{claim}: {said}");
    }
    assert!(held(&rig.desk.got).is_empty(), "the core was asked nothing of all that");
}

#[test]
fn an_agent_that_has_no_card_here_or_is_not_offered_the_tools_is_not_bound() {
    let attended = Attended::new();
    // Binding still rejects missing cards even though eligibility is vendor-independent.
    for agent in ["nobody", ""] {
        assert!(attended.bind("t", agent, &initialize(true), Origin::Person).is_err(), "{agent:?}");
    }
    assert!(attended.bind("bad thread", "codex", &initialize(true), Origin::Person).is_err());
    assert!(attended.bind("", "codex", &initialize(true), Origin::Person).is_err());
    assert!(attended.capabilities("t").is_none() && attended.capabilities("bad thread").is_none());
    // Pi has its own card and binds under its own Thread like the other examples.
    for agent in ["claude", "codex", "omp", "pi"] {
        let caps = attended.bind(agent, agent, &initialize(true), Origin::Person).expect("a known agent binds");
        assert_eq!(caps.agent, agent);
    }
}

#[test]
fn a_thread_that_is_bound_again_starts_as_new_and_one_that_ended_is_let_go_of() {
    let rig = Rig::new();
    rig.look();
    assert_eq!(rig.attended.frames_of(THREAD), 1);
    let bound = rig.attended.bind(THREAD, "claude", &initialize(false), Origin::Person).expect("bound again");
    assert_eq!((bound.agent, bound.images), ("claude", false));
    assert_eq!(rig.attended.frames_of(THREAD), 0, "nothing looked at carries over to the new agent");
    assert_eq!(rig.attended.capabilities(THREAD).map(|caps| caps.agent), Some("claude"));
    rig.attended.unbind(THREAD);
    let said = rig.call(json!({ "op": "preview" }));
    assert_eq!(code(&said), "unbound");
    assert_eq!(rig.attended.capabilities(THREAD), None);
}

#[test]
fn a_pause_or_a_stop_makes_the_agent_look_again_before_it_acts() {
    let rig = Rig::new();
    for takes_away in ["pause", "stop"] {
        let (frame, _) = rig.look();
        assert_eq!(rig.attended.frames_of(THREAD), 1);
        let said = rig.call(json!({ "op": takes_away }));
        assert_eq!(said["ok"], true, "{takes_away}: {said}");
        assert_eq!(rig.attended.frames_of(THREAD), 0, "{takes_away} forgets what was looked at");
        let act = json!({ "op": "act", "frame": frame, "selector": { "role": "button", "name": "Save" }, "action": { "kind": "press" } });
        assert_eq!(code(&rig.call(act.clone())), "look_first", "{takes_away}");
        assert_eq!(rig.call(json!({ "op": "resume" }))["ok"], true);
        assert_eq!(code(&rig.call(act)), "look_first", "going on does not bring back what was looked at");
    }
    assert_eq!(rig.desk.presses(), 0);
    assert_eq!((rig.desk.asked("pause").len(), rig.desk.asked("stop").len()), (1, 1));
}

#[test]
fn the_core_is_asked_in_the_words_of_v1_and_of_what_was_read_and_nothing_else() {
    let rig = Rig::new();
    let (frame, _) = rig.look();
    let selector = json!({ "role": "button", "name": "Save" });
    rig.call(json!({ "op": "show", "frame": frame, "selector": selector, "action": { "kind": "press", "explain": "this one" } }));
    rig.call(json!({ "op": "act", "frame": frame, "selector": selector, "action": { "kind": "press", "explain": "this one" } }));
    let allowed = ["v", "op", "thread", "lease", "window", "generation", "frame", "selector", "action", "scope"];
    for request in held(&rig.desk.got).iter() {
        for key in request.as_object().map(|map| map.keys().cloned().collect::<Vec<_>>()).unwrap_or_default() {
            assert!(allowed.contains(&key.as_str()), "{key} went to the core: {request}");
        }
        assert_eq!((request["v"].clone(), request["thread"].as_str(), request["lease"].as_str()), (json!(1), Some(THREAD), Some(LEASE)), "{request}");
    }
    for request in rig.desk.asked("show").into_iter().chain(rig.desk.asked("act")) {
        let keys: Vec<&String> = request["selector"].as_object().map(|map| map.keys().collect()).unwrap_or_default();
        assert_eq!(keys, ["id", "role", "name"], "the core is told which element, as the tree named it: {request}");
        assert_eq!(request["selector"]["id"], "b1");
    }
}

#[test]
fn a_core_that_does_not_answer_in_the_form_is_a_refusal_and_its_evidence_is_kept_short_and_has_no_place() {
    for nonsense in [json!("yes"), json!(null), json!({ "reason": "fine" }), json!({ "ok": "yes" }), json!([true])] {
        let attended = Attended::new();
        let said = nonsense.clone();
        attended.connect(move |_: &Value| said.clone());
        attended.bind(THREAD, "codex", &initialize(true), Origin::Person).expect("bound");
        let answer = attended.handle(&json!({ "v": 1, "op": "resume", "thread": THREAD, "lease": LEASE, "window": WINDOW, "generation": GENERATION }));
        assert_eq!((answer["ok"].clone(), code(&answer)), (json!(false), "bad_answer"), "{nonsense}");
    }
    let attended = Attended::new();
    attended.connect(|_: &Value| {
        json!({ "ok": true, "reason": "went\u{202e} well", "evidence": {
            "x": 5, "bounds": { "x": 1 }, "note": "n".repeat(500), "deep": { "a": { "b": { "c": { "d": 1 } } } }, "list": (0..100).collect::<Vec<_>>() } })
    });
    attended.bind(THREAD, "codex", &initialize(true), Origin::Person).expect("bound");
    let answer = attended.handle(&json!({ "v": 1, "op": "resume", "thread": THREAD, "lease": LEASE, "window": WINDOW, "generation": GENERATION }));
    assert_eq!((answer["ok"].clone(), answer["reason"].as_str()), (json!(true), Some("went well")));
    let evidence = &answer["evidence"];
    assert!(evidence.get("x").is_none() && evidence.get("bounds").is_none(), "{evidence}");
    assert_eq!(evidence["note"].as_str().map(|note| note.chars().count()), Some(200));
    assert_eq!(evidence["list"].as_array().map(Vec::len), Some(32));
    assert!(evidence["deep"]["a"]["b"]["c"].is_null(), "evidence goes down a few levels and no more: {evidence}");
}

#[test]
fn a_refusal_of_the_core_without_a_reason_still_says_that_it_is_one() {
    let attended = Attended::new();
    attended.connect(|_: &Value| json!({ "ok": false }));
    attended.bind(THREAD, "codex", &initialize(true), Origin::Person).expect("bound");
    let answer = attended.handle(&json!({ "v": 1, "op": "resume", "thread": THREAD, "lease": LEASE, "window": WINDOW, "generation": GENERATION }));
    assert_eq!((answer["ok"].clone(), answer["reason"].as_str()), (json!(false), Some("refused")));
}
