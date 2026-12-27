#[path = "kit.rs"]
mod kit;

use super::super::Core;
use kit::{Rig, held};
use serde_json::{Value, json};

fn act(frame: &str, selector: Value) -> Value {
    json!({"op":"act","frame":frame,"selector":selector,"action":{"kind":"press"},"return_observation":true})
}

// Separate the core's observation during the transition from the next ordinary tool preview.
fn delayed(extra: Value, edit: impl FnOnce(&mut Value)) -> (Rig, Value, bool) {
    let rig = Rig::new();
    *held(&rig.desk.root) = json!({"id":"root","role":"window","children":[
        {"id":"source","role":"AXButton","name":"α"},
        {"id":"side","role":"AXButton","name":"θ"}
    ]});
    let (frame, mut receipt) = rig.look();
    receipt["frame"] = "during".into();
    let first = &mut receipt["root"]["children"][0];
    let selector = json!({"role":first["role"],"name":first["name"]});
    first["enabled"] = false.into();
    edit(&mut held(&rig.desk.root));
    let inner = rig.desk.core();
    rig.attended.connect(move |request: &Value| {
        let mut reply = inner.ask(request);
        if request["op"] == "act" {
            reply["evidence"]["result"] = json!({"status":"changed"});
            reply["tree"] = receipt.clone();
        } else {
            reply.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
            if extra.get("frame").is_some() {
                reply["tree"]["frame"] = extra["frame"].clone();
            }
        }
        reply
    });
    let (answer, failed) = rig.call_error(act(&frame, selector));
    (rig, answer, failed)
}

#[test]
fn a_delayed_successor_uses_its_own_frame_and_approval() {
    let (rig, answer, failed) = delayed(json!({}), |root| {
        root["children"][0] = json!({"id":"next","role":"AXButton","name":"Δ-74"});
    });
    assert!(!failed, "{answer}");
    assert_eq!(answer["evidence"]["result"]["effect"], "disabled");
    let frame = answer["tree"]["frame"].as_str().unwrap();
    let selector = json!({"id":answer["tree"]["root"]["children"][0]["id"]});
    assert!(rig.call_error(act("during", selector.clone())).1);
    rig.attended.connect(rig.desk.core());
    rig.desk.yes.store(false, std::sync::atomic::Ordering::SeqCst);
    assert!(rig.call_error(act(frame, selector)).1);
    let calls = rig.desk.asked("act");
    assert_eq!(calls.len(), 2);
    assert_eq!(calls[1]["selector"]["id"], "next");
    assert_eq!(calls[0]["selector"]["id"], "source");
}

#[test]
fn native_window_details_are_not_the_window_id_or_a_substitute_for_it() {
    let details = json!({"app":"Editor","title":"Notes"});
    for (window, description, accepted) in [
        (kit::WINDOW, details.clone(), true),
        ("other", details.clone(), false),
        (kit::WINDOW, json!({"app":"Editor","title":"Notes","id":"other"}), false),
        (kit::WINDOW, json!("other"), false),
    ] {
        let rig = Rig::new();
        let inner = rig.desk.core();
        rig.attended.connect(move |request: &Value| {
            let mut reply = inner.ask(request);
            reply["evidence"]["window"] = description.clone();
            reply["tree"]["window"] = json!(window);
            reply
        });
        let (reply, failed) = rig.call_error(json!({"op":"preview"}));
        assert_eq!(!failed, accepted, "{reply}");
        assert_eq!(rig.attended.frames_of(kit::THREAD), usize::from(accepted));
    }
    let (_, reply, failed) = delayed(json!({"evidence":{"window":details}}), |_| {});
    assert!(!failed && reply.get("tree").is_some(), "{reply}");
}

#[test]
fn a_contradicted_preview_cannot_authorize_a_step() {
    for fault in [
        json!({"verified":false}), json!({"evidence":{"partial":true}}), json!({"frame":"during"}),
        json!({"thread":"elsewhere"}), json!({"scope":"display"}), json!({"evidence":{"code":"paused"}}),
    ] {
        let (rig, answer, failed) = delayed(fault, |_| {});
        assert!(failed && answer.get("tree").is_none(), "{answer}");
        assert_eq!(rig.attended.frames_of(kit::THREAD), 0);
        assert_eq!(rig.attended.counts().observed, 0);
    }
}

#[test]
fn the_first_duplicate_cannot_silently_become_the_only_survivor() {
    let mut rig = Rig::new();
    *held(&rig.desk.root) = json!({"id":"container","children":[
        {"id":"x","name":"ψ","role":"item"}, {"id":"y","name":"ψ","role":"item"}
    ]});
    let (frame, tree) = rig.look();
    let rows = tree["root"]["children"].as_array().unwrap();
    let twin = &rows[0];
    let mut step = act(&frame, json!({"role":twin["role"],"name":twin["name"],"index":0}));
    step["return_observation"] = false.into();
    assert!(!rig.call_error(step).1);
    let recipe = rig.call(json!({"op":"replay"}));
    let recorded = &recipe["evidence"]["recipe"]["steps"][0];
    assert!(rig.call(json!({"op":"pause"}))["ok"] == true);
    rig.host.lease.push_str("-renewed");
    assert!(rig.call(json!({"op":"resume"}))["ok"] == true);
    assert!(rig.call_error(act(&frame, recorded["selector"].clone())).1);
    held(&rig.desk.root)["children"].as_array_mut().unwrap().retain(|row| row["id"] != twin["id"]);
    let (fresh, tree) = rig.look();
    assert!(rig.call_error(act(&fresh, recorded["selector"].clone())).1);
    assert_eq!(rig.desk.asked("act").len(), 1);
    let remaining = &tree["root"]["children"][0];
    let mut resolved = recorded["selector"].clone();
    resolved["id"] = remaining["id"].clone();
    rig.desk.yes.store(false, std::sync::atomic::Ordering::SeqCst);
    assert!(rig.call_error(act(&fresh, resolved)).1);
    let calls = rig.desk.asked("act");
    assert_eq!(calls.len(), 2);
    assert_eq!(calls[1]["selector"]["id"], remaining["id"]);
}

#[test]
fn the_same_slot_in_another_group_is_not_the_next_control() {
    let (rig, answer, failed) = delayed(json!({}), |root| {
        let control = root["children"][0].take();
        root["children"][0] = json!({"id":"another","role":"group","children":[control]});
    });
    assert!(failed && answer.get("tree").is_none());
    assert_eq!(rig.desk.asked("act").len(), 1);
}

#[test]
fn the_next_observation_is_local_to_the_persons_thread() {
    use super::Origin;
    let (rig, answer, failed) = delayed(json!({}), |root| {
        root["children"][0]["name"] = "ε".into();
    });
    assert!(!failed);
    let frame = answer["tree"]["frame"].as_str().unwrap();
    let selector = json!({"id":answer["tree"]["root"]["children"][0]["id"]});
    let mut other = rig.host.clone();
    other.thread.push_str("-separate");
    rig.attended.bind(&other.thread, "claude", &kit::initialize(false), Origin::Person).unwrap();
    let foreign = super::mcp::call_with(&rig.attended, &other, &act(frame, selector.clone()));
    assert_eq!(foreign["isError"], true);
    for kind in ["invoke_at_point", "key_sequence"] {
        let mut bad = act(frame, selector.clone());
        bad["action"]["kind"] = kind.into();
        assert!(rig.call_error(bad).1);
    }
    assert_eq!(rig.desk.asked("act").len(), 1);
    let inner = rig.desk.core();
    let mut observed = answer["tree"].clone();
    observed["root"]["children"][0]["enabled"] = false.into();
    observed["frame"] = "last".into();
    rig.attended.connect(move |request: &Value| {
        let mut reply = inner.ask(request);
        if request["op"] == "act" {
            reply["evidence"]["result"] = json!({"status":"changed"});
            reply["tree"] = observed.clone();
        }
        reply
    });
    let mut last = act(frame, selector);
    last["return_observation"] = false.into();
    assert!(!rig.call_error(last).1);
    assert_eq!(rig.attended.counts().observed, 2);
    assert_eq!(rig.desk.asked("act").len(), 2);
}

#[test]
fn a_hidden_branch_cannot_supply_an_ordinal_or_a_continuation() {
    for marker in [json!({"truncated":true}), json!({"omitted":1})] {
        let rig = Rig::new();
        *held(&rig.desk.root) = json!({"id":"r","children":[
            {"id":"group","children":[{"id":"a","role":"item"},{"id":"b","role":"item"}]}
        ]});
        held(&rig.desk.root)["children"][0].as_object_mut().unwrap().extend(marker.as_object().unwrap().clone());
        let (frame, tree) = rig.look();
        assert_eq!(tree["truncated"], true);
        assert!(rig.call_error(act(&frame, json!({"role":"item","index":1}))).1);
        assert!(rig.desk.asked("act").is_empty());
    }
}

#[test]
fn an_older_cached_frame_cannot_select_after_a_new_read() {
    let rig = Rig::new();
    let (old, tree) = rig.look();
    let selector = json!({"id":tree["root"]["children"][0]["id"]});
    held(&rig.desk.root)["children"][0]["name"] = "Κ-203".into();
    let (current, _) = rig.look();
    let (refusal, failed) = rig.call_error(act(&old, selector.clone()));
    assert!(failed && refusal["ok"] == false);
    assert!(rig.desk.asked("act").is_empty());
    let mut request = act(&current, selector);
    request["return_observation"] = false.into();
    assert!(!rig.call_error(request).1);
    assert_eq!(rig.desk.asked("act").len(), 1);
}
