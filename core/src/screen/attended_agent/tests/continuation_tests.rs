#[path = "kit.rs"]
mod kit;

use super::super::Core;
use kit::{Rig, held};
use serde_json::{Value, json};

fn act(frame: &str, selector: Value) -> Value {
    json!({"op":"act","frame":frame,"selector":selector,"action":{"kind":"press"},"return_observation":true})
}

// Shapes at link/agent.rs after handle translation. The Mac describes the
// application on reads. Windows can send just the resolved target on dispatch.
fn native_chain(role: &'static str, damage: impl Fn(&mut Value) + Send + Sync + 'static) -> (Rig, Value, bool) {
    let rig = Rig::new();
    let name = format!("{role}-{}", rig.host.generation);
    let mut root = json!({"id":"1","role":"AXWindow","children":[
        {"id":"8","role":role,"name":name,"enabled":true},
        {"id":"9","role":"AXSecureTextField","secure":true,"children":[
            {"id":"10","role":"AXStaticText","name":"masked-child","value":"protected-sample"}
        ]}
    ]});
    let mac = role == "AXButton";
    if !mac {
        root = json!({"id":"root","role":"Window","children":[
            {"id":"27","role":"Edit","secure":true,"value":"protected-sample"},
            {"id":"34","role":"Button","name":name,"enabled":true,"focused":true}
        ]});
    }
    let at = usize::from(!mac);
    let pressed = root["children"][at].clone();
    let mut receipt = root.clone();
    if mac {
        receipt["children"][at]["enabled"] = false.into();
    } else {
        receipt["children"][at]["name"] = format!("{}-β", pressed["name"].as_str().unwrap()).into();
    }
    *held(&rig.desk.root) = root;
    let inner = rig.desk.core();
    let sent = std::sync::atomic::AtomicBool::new(false);
    rig.attended.connect(move |request: &Value| {
        let mut reply = inner.ask(request);
        let dispatched = request["op"] == "act";
        if dispatched {
            assert!(!sent.swap(true, std::sync::atomic::Ordering::SeqCst));
            assert_eq!(request["selector"]["id"], pressed["id"]);
            reply["tree"] = json!({"frame":"snapshot-k","window":request["window"],"generation":request["generation"],"root":receipt});
            reply["evidence"] = json!({"target":{"ref":pressed["id"],"name":pressed["name"],"role":role,
                "enabled":true,"secure":false},"result":{"status":"changed"}});
        } else if request["op"] == "preview" && sent.load(std::sync::atomic::Ordering::SeqCst) {
            reply["tree"]["root"] = receipt.clone();
            if mac {
                reply["tree"]["root"]["children"][at] = json!({"id":"23","role":role,"name":"Σ-91","enabled":true});
            }
        }
        reply["evidence"]["state"] = "running".into();
        if mac && !dispatched {
            reply["evidence"]["window"] = json!({"app":"Σ","title":reply["tree"]["frame"]});
        }
        if dispatched {
            damage(&mut reply);
        }
        reply
    });
    let (frame, preview) = rig.look();
    assert!(!preview.to_string().contains("protected-sample"));
    assert!(!preview.to_string().contains("masked-child"));
    let (reply, failed) = rig.call_error(act(&frame, json!({"id":preview["root"]["children"][at]["id"]})));
    (rig, reply, failed)
}

#[test]
fn native_receipts_and_the_following_read_keep_separate_targets() {
    for (role, effect) in [("AXButton", "disabled"), ("Button", "replaced")] {
        let (rig, reply, failed) = native_chain(role, |_| {});
        assert!(!failed, "{reply}");
        assert_eq!(reply["evidence"]["result"]["effect"], effect);
        assert_eq!(reply["evidence"]["next"], "check_goal");
        assert!(!reply.to_string().contains("protected-sample"));
        assert!(!reply.to_string().contains("masked-child"));
        assert_eq!(rig.desk.asked("act").len(), 1);
        assert_eq!(rig.desk.asked("preview").len(), 2);
        assert_eq!(rig.attended.counts().observed, 1);
    }
}

#[test]
fn contradictory_dispatch_or_incomplete_read_cannot_release_another_press() {
    for role in ["Button", "AXButton"] {
        for (path, key, value) in [
            ("/evidence/target", "ref", json!("unrelated")),
            ("/evidence/target", "secure", json!(true)),
            ("/evidence/target", "name", json!("unrelated")),
            ("/evidence", "state", json!("paused")),
            ("/evidence/result", "ok", json!(false)),
            ("/evidence/result", "window", json!("foreign")),
            ("/tree", "code", json!("stale")),
            ("/tree", "window", json!("unbound")),
            ("/tree/root", "partial", json!(true)),
            ("/tree/root/children/0", "partial", json!(true)),
        ] {
            let (rig, reply, failed) = native_chain(role, move |answer| {
                answer.pointer_mut(path).unwrap()[key] = value.clone();
            });
            assert!(failed && reply.get("tree").is_none(), "{reply}");
            assert!(reply["evidence"].get("target").is_none());
            assert_eq!(reply["evidence"]["next"], "stop_unverified");
            assert_eq!(rig.attended.counts().observed, 0);
            assert_eq!(rig.desk.asked("preview").len(), 1);
            assert_eq!(rig.desk.asked("act").len(), 1);
        }
    }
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
    let details = json!({"app":std::module_path!(),"title":format!("{} · {}", kit::GENERATION, kit::THREAD)});
    let mut conflicting = details.clone();
    conflicting["id"] = "other".into();
    for (window, description, accepted) in [
        (kit::WINDOW, details.clone(), true),
        ("other", details.clone(), false),
        (kit::WINDOW, conflicting, false),
        (kit::WINDOW, json!({"app":7,"title":kit::WINDOW}), false),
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
        json!({"evidence":{"state":"paused"}}), json!({"evidence":{"result":{"status":"unverified"}}}),
        json!({"evidence":{"error":"interrupted"}}), json!({"evidence":{"ok":false}}),
    ] {
        let (rig, answer, failed) = delayed(fault, |_| {});
        assert!(failed && answer.get("tree").is_none(), "{answer}");
        assert_eq!(rig.attended.frames_of(kit::THREAD), 0);
        assert_eq!(rig.attended.counts().observed, 0);
    }
}

#[test]
fn a_partial_or_disabled_container_cannot_offer_a_delayed_successor() {
    for (field, flag) in [("partial", true), ("enabled", false)] {
        let (rig, reply, failed) = delayed(json!({}), |root| {
            root[field] = flag.into();
            root["children"][0]["name"] = "χ-78".into();
        });
        assert!(failed && reply.get("tree").is_none(), "{reply}");
        assert_eq!(rig.attended.frames_of(kit::THREAD), 0);
        assert_eq!(rig.attended.counts().observed, 0);
        assert_eq!(rig.desk.asked("act").len(), 1);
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


fn switch_request(frame: &str, expected: bool) -> Value {
    json!({"op":"act","frame":frame,"selector":{"role":"AXSwitch","name":"Dark Mode"},
        "action":{"kind":"press","expected_checked":expected},"return_observation":true})
}

#[test]
fn requested_switch_state_is_idempotent_and_rechecked_after_one_press() {
    for expected in [true, false] {
        let rig = Rig::new();
        let switch = |on| json!({"id":"dark","role":"AXSwitch","name":"Dark Mode","checked":on});
        *held(&rig.desk.root) = switch(!expected);
        let (old, _) = rig.look();
        // Another action enabled the requested state while the client was thinking.
        *held(&rig.desk.root) = switch(expected);
        let (answer, failed) = rig.call_error(switch_request(&old, expected));
        assert!(!failed, "{answer}");
        assert_eq!(answer["evidence"]["sent"], false);
        assert_eq!(answer["evidence"]["result"]["effect"], "already_set");
        assert_eq!(rig.attended.counts().sent, 0);
        assert!(rig.desk.asked("act").is_empty());

        *held(&rig.desk.root) = switch(!expected);
        let (frame, _) = rig.look();
        let inner = rig.desk.core();
        let desk = rig.desk.clone();
        rig.attended.connect(move |request: &Value| {
            let mut answer = inner.ask(request);
            if request["op"] == "act" {
                assert!(request["action"].get("expected_checked").is_none());
                *held(&desk.root) = switch(expected);
                answer["tree"] = json!({"frame":"receipt","window":request["window"],"generation":request["generation"],"root":switch(expected)});
                answer["evidence"]["result"] = json!({"status":"changed"});
            }
            answer
        });
        let (answer, failed) = rig.call_error(switch_request(&frame, expected));
        assert!(!failed, "{answer}");
        assert_eq!(answer["evidence"]["result"]["effect"], "toggled");
        assert_eq!(answer["evidence"]["result"]["checked"], expected);
        assert_eq!(answer["tree"]["root"]["checked"], expected);
        assert_eq!(rig.desk.asked("act").len(), 1);
    }
}

#[test]
fn a_stale_named_target_gets_one_lookup_but_a_lost_reply_never_repeats_input() {
    let rig = Rig::new();
    let (frame, _) = rig.look();
    held(&rig.desk.root)["children"][0]["id"] = "moved".into();
    rig.look();
    let inner = rig.desk.core();
    rig.attended.connect(move |request: &Value| {
        let answer = inner.ask(request);
        if request["op"] == "act" { Value::Null } else { answer }
    });
    let selector = json!({"role":"button","name":"Save"});
    let (answer, failed) = rig.call_error(act(&frame, selector.clone()));
    assert!(failed && answer["evidence"]["recovery"] == "observe_only_do_not_repeat", "{answer}");
    assert_eq!(rig.desk.asked("preview").len(), 3);
    assert_eq!(rig.desk.asked("act")[0]["selector"]["id"], "moved");
    let (fresh, _) = rig.look();
    assert!(rig.call_error(act(&fresh, selector)).1);
    assert_eq!(rig.desk.asked("act").len(), 1);
}

#[test]
fn an_ambiguous_switch_never_gets_a_press() {
    let rig = Rig::new();
    let switch = |id| json!({"id":id,"role":"AXSwitch","name":"Dark Mode","checked":false});
    *held(&rig.desk.root) = json!({"id":"root","role":"AXWindow","children":[switch("one")]});
    let (frame, _) = rig.look();
    held(&rig.desk.root)["children"] = json!([switch("one"),switch("two")]);
    assert!(rig.call_error(switch_request(&frame, true)).1);
    assert!(rig.desk.asked("act").is_empty());
}

#[test]
fn missing_switch_receipt_recovers_only_through_a_fresh_read() {
    for changed in [true, false] {
        let rig = Rig::new();
        *held(&rig.desk.root) = json!({"id":"dark","role":"AXSwitch","name":"Dark Mode","checked":false});
        let (frame, _) = rig.look();
        let inner = rig.desk.core();
        let desk = rig.desk.clone();
        rig.attended.connect(move |request: &Value| {
            let answer = inner.ask(request);
            if request["op"] == "act" { held(&desk.root)["checked"] = changed.into(); }
            answer
        });
        let (answer, failed) = rig.call_error(switch_request(&frame, true));
        assert_eq!(failed, !changed, "{answer}");
        if changed {
            assert_eq!(answer["evidence"]["result"]["effect"], "state_observed");
            assert_eq!(answer["tree"]["root"]["checked"], true);
        } else {
            let (fresh, _) = rig.look();
            assert!(rig.call_error(switch_request(&fresh, true)).1);
        }
        assert_eq!(rig.desk.asked("act").len(), 1);
    }
}

#[test]
fn timeout_after_the_button_event_allows_reads_but_never_a_second_event() {
    let rig = Rig::new();
    *held(&rig.desk.root) = json!({"id":"b1","role":"Button","name":"Open"});
    let inner = rig.desk.core();
    rig.attended.connect(move |request: &Value| {
        let reply = inner.ask(request);
        if request["op"] == "act" { json!({"ok":false,"evidence":{"code":"timeout"}}) } else { reply }
    });
    let press = json!({"op":"act","button":"Open"});
    let (answer, failed) = rig.call_error(press.clone());
    assert!(failed, "{answer}");
    assert_eq!(answer["evidence"]["dispatch"], "unknown");
    assert_eq!(answer["evidence"]["result"]["status"], "unverified");
    assert_eq!(answer["evidence"]["recovery"], "observe_only_do_not_repeat");
    rig.look();
    assert!(rig.call_error(press).1);
    assert_eq!(rig.desk.presses(), 1);
}

#[test]
fn canvas_form_continues_on_the_new_observation_without_retyping_or_extra_images() {
    for (button, edit) in [("AXButton", "AXTextField"), ("Button", "Edit")] {
        let rig = Rig::new();
        let mut children: Vec<_> = (0..5).map(|id| json!({"id":format!("b{id}"),"role":button,
            "name":format!("Option {id}")})).collect();
        children.push(json!({"id":"canvas","role":"Canvas","scrollable":true}));
        children.push(json!({"id":"search","role":edit,"name":"Search","focused":true,"value":""}));
        *held(&rig.desk.root) = json!({"id":"window","role":"window","children":children});
        let desk = rig.desk.clone();
        let inner = desk.core();
        rig.attended.connect(move |request: &Value| {
            let mut answer = inner.ask(request);
            if request["op"] != "act" { return answer }
            let mut root = held(&desk.root);
            let index = desk.asked("act").len();
            match request["action"]["kind"].as_str() {
                Some("scroll") => root["children"][5]["name"] = json!(format!("page {index}")),
                Some("set_value") => root["children"][6]["value"] = request["action"]["value"].clone(),
                Some("press") => root["children"][0]["enabled"] = false.into(),
                _ => panic!("unexpected action"),
            }
            answer["tree"] = json!({"frame":format!("receipt{index}"),"window":request["window"],
                "generation":request["generation"],"root":*root});
            answer["evidence"]["verified"] = true.into();
            answer["evidence"]["result"] = json!({"status":"changed"});
            answer
        });
        let (missing, failed) = rig.call_error(json!({"op":"act","button":"Export"}));
        assert!(failed && missing["evidence"]["dispatch"] == "not_sent");
        let mut frame = missing["evidence"]["missing_target"]["frame"].clone();
        for index in 0..12 {
            let (id, action, effect) = match index {
                10 => ("search", json!({"kind":"set_value","value":"Москва 42"}), "text_entered"),
                11 => ("b0", json!({"kind":"press"}), "disabled"),
                _ => ("canvas", json!({"kind":"scroll","value":"down"}), "scrolled"),
            };
            let (answer, failed) = rig.call_error(json!({"op":"act","frame":frame,"selector":{"id":id},
                "action":action,"return_observation":true}));
            assert!(!failed, "{answer}");
            assert_eq!(answer["evidence"]["result"]["effect"], effect, "{answer}");
            assert_eq!(answer["evidence"]["dispatch"], "sent");
            assert_eq!(answer["next_observation"]["frame"], answer["tree"]["frame"]);
            frame = answer["next_observation"]["frame"].clone();
        }
        assert_eq!(held(&rig.desk.typed).len(), 1);
        assert_eq!(rig.desk.asked("act").len(), 12);
        assert_eq!(rig.attended.counts().pictures, 0);
    }
}
