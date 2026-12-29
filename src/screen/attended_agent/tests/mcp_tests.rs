//! The tool that an agent calls: what it lists for the agent to say, and how a call is put together with what only the host knows.

use super::super::mcp::{Host, TOOL, compose, tool};
use super::super::request::read;
use super::kit::Rig;
use serde_json::{Value, json};

fn host() -> Host {
    Host { thread: "t".into(), lease: "l".into(), window: Some("w".into()), generation: "g".into() }
}

fn words(value: &Value) -> Vec<String> {
    value.as_array().map(|list| list.iter().filter_map(|word| word.as_str().map(str::to_string)).collect()).unwrap_or_default()
}

#[test]
fn the_tool_lists_only_what_an_agent_may_say() {
    let tool = tool();
    assert_eq!(tool["name"], TOOL);
    assert!(TOOL.starts_with("screen_"), "it is named as the tools of the screen are");
    let schema = &tool["inputSchema"];
    assert_eq!(schema["additionalProperties"], false);
    assert_eq!(schema["required"], json!(["op"]));
    let said: Vec<&String> = schema["properties"].as_object().map(|map| map.keys().collect()).unwrap_or_default();
    // The live host now accepts ordered lists and since_observation_id for unchanged frame skips.
    assert_eq!(said, ["op", "button", "buttons", "scope", "frame", "selector", "action", "return_observation", "since_observation_id", "image"]);
    let list = &schema["properties"]["buttons"];
    assert_eq!(list["type"], "array");
    assert_eq!(list["items"]["type"], "string");
    assert_eq!(list["items"]["minLength"], 1);
    assert_eq!(list["minItems"], 2);
    assert_eq!(list["maxItems"], 8);
    assert_eq!(list["uniqueItems"], true);
    for host_key in ["v", "thread", "lease", "window", "generation"] {
        assert!(schema["properties"].get(host_key).is_none(), "{host_key} is the host's to say");
    }
    assert_eq!(schema["properties"]["selector"]["additionalProperties"], false);
    assert_eq!(schema["properties"]["action"]["additionalProperties"], false);
    assert!(tool["description"].as_str().is_some_and(|text| text.contains("not the person's") && text.contains("never by where it is")));
}

#[test]
fn the_action_schema_excludes_extra_values_before_tool_review() {
    let schema = &tool()["inputSchema"]["properties"]["action"];
    let variants = schema["oneOf"].as_array().expect("action forms");
    for kind in words(&schema["properties"]["kind"]["enum"]) {
        for supplied in [false, true] {
            let matching = variants.iter().filter(|shape| {
                let accepts = shape["properties"]["value"].is_object() || shape["additionalProperties"] != false;
                let required = words(&shape["required"]).iter().any(|key| key == "value");
                words(&shape["properties"]["kind"]["enum"]).contains(&kind)
                    && if supplied { accepts } else { !required }
            }).count();
            let mut action = example(&kind);
            action.as_object_mut().unwrap().remove("value");
            if supplied {
                action["value"] = json!("Save");
            }
            let ask = json!({"op":"act","frame":"f","selector":{"id":"e1"},"action":action});
            let allowed = read(&compose(&host(), &ask).expect("host")).is_ok();
            assert_eq!(matching, usize::from(allowed), "{ask}");
        }
    }
}

#[test]
fn every_word_the_tool_lists_is_a_word_the_adapter_reads() {
    let schema = tool()["inputSchema"].clone();
    let base = json!({ "v": 1, "thread": "t", "lease": "l", "window": "w", "generation": "g" });
    let with = |extra: Value| {
        let mut request = base.clone();
        if let (Some(into), Some(from)) = (request.as_object_mut(), extra.as_object()) {
            into.extend(from.clone());
        }
        request
    };
    for op in words(&schema["properties"]["op"]["enum"]) {
        let request = match op.as_str() {
            "show" => with(json!({ "op": op, "frame": "f", "selector": { "id": "e1" } })),
            "act" => with(json!({ "op": op, "frame": "f", "selector": { "id": "e1" }, "action": { "kind": "press" } })),
            _ => with(json!({ "op": op })),
        };
        assert!(read(&request).is_ok(), "{op}: {:?}", read(&request));
    }
    let kinds = words(&schema["properties"]["action"]["properties"]["kind"]["enum"]);
    // The native links now accept reviewed edits, scrolling, chords and waits.
    assert_eq!(kinds, ["press", "set_value", "scroll", "press_key", "wait"]);
    let variants = schema["properties"]["action"]["oneOf"].as_array().unwrap();
    let nested: Vec<_> = variants.iter().flat_map(|v| words(&v["properties"]["kind"]["enum"])).collect();
    assert_eq!(nested, kinds);
    assert!(schema["properties"]["action"]["properties"].get("value").is_some());
    for kind in kinds {
        let action = example(&kind);
        let request = with(json!({ "op": "act", "frame": "f", "selector": { "id": "e1" }, "action": action }));
        assert!(read(&request).is_ok(), "{kind}: {:?}", read(&request));
    }
    for scope in words(&schema["properties"]["scope"]["enum"]) {
        assert!(read(&with(json!({ "op": "preview", "scope": scope }))).is_ok(), "{scope}");
    }
    let selector_keys: Vec<String> = schema["properties"]["selector"]["properties"].as_object().map(|map| map.keys().cloned().collect()).unwrap_or_default();
    assert_eq!(selector_keys, ["id", "role", "name", "index"]);
}

#[test]
fn a_lease_of_a_window_does_not_reach_the_display() {
    let said = json!({ "op": "preview", "scope": "display" });
    assert_eq!(compose(&host(), &said).map_err(|refused| refused.code), Err("scope"));
    let rig = Rig::new();
    let (answer, was_error) = rig.call_error(said);
    assert_eq!((answer["ok"].clone(), answer["evidence"]["code"].as_str(), was_error), (json!(false), Some("scope"), true));
    assert!(rig.desk.asked("preview").is_empty(), "the core was not asked");
    let window = rig.call(json!({ "op": "preview", "scope": "window" }));
    assert_eq!(window["ok"], true, "{window}");
}

#[test]
fn a_call_is_the_agents_words_with_the_hosts_keys_put_in_last() {
    let request = compose(&host(), &json!({ "op": "preview", "scope": "window" })).expect("composed");
    assert_eq!(request, json!({ "op": "preview", "scope": "window", "v": 1, "thread": "t", "lease": "l", "generation": "g", "window": "w" }));
    let display = Host { window: None, ..host() };
    let request = compose(&display, &json!({ "op": "preview", "scope": "display" })).expect("composed");
    assert!(request.get("window").is_none(), "the lease of the display is of no window");
    for not_an_object in [json!([]), json!("op"), json!(null), json!(3)] {
        assert_eq!(compose(&host(), &not_an_object).map_err(|refused| refused.code), Err("malformed"));
    }
    for key in ["v", "thread", "lease", "window", "generation"] {
        let said = json!({ "op": "preview", (key): "mine" });
        assert_eq!(compose(&host(), &said).map_err(|refused| refused.code), Err("host_key"), "{key}");
    }
}

#[test]
fn the_advertised_example_is_a_single_valid_press() {
    let example = super::super::mcp::NAMED_PRESS;
    assert!(tool()["description"].as_str().unwrap().contains(example));
    let rig = Rig::new();
    let answer = rig.call(serde_json::from_str(example).unwrap());
    assert_eq!(answer["ok"], true, "{answer}");
    assert_eq!(rig.desk.presses(), 1);
}

#[test]
fn a_named_press_looks_first_and_asks_once_in_the_same_window() {
    let rig = Rig::new();
    let answer = rig.call(json!({"op":"act","button":"save"}));
    assert_eq!(answer["ok"], true, "{answer}");
    let asked = rig.desk.asked("act");
    assert_eq!(asked.len(), 1);
    assert_eq!(asked[0]["frame"], "frame-1");
    assert_eq!(rig.desk.presses(), 1);
    assert!(answer.get("tree").is_none());
}

#[test]
fn a_named_press_cannot_guess_or_extend_the_lease() {
    let mut rig = Rig::new();
    for bad in [
        json!({"op":"act","button":"Cancel"}), json!({"op":"act","button":"Delete"}),
        json!({"op":"act","button":"Sav"}), json!({"op":"act","button":"Name"}),
        json!({"op":"act","button":"Save","frame":"old"}), json!({"op":"act","button":"Save","lease":"other"}),
        json!({"op":"preview","button":"Save"}), json!({"op":"act","button":"Save","scope":"display"}),
    ] {
        assert!(rig.call_error(bad.clone()).1, "{bad}");
    }
    rig.host.window = None;
    assert!(rig.call_error(json!({"op":"act","button":"Save"})).1);
    assert!(rig.desk.asked("act").is_empty());
    let bot = Rig::of(super::super::Origin::Bot, true);
    assert!(bot.call_error(json!({"op":"act","button":"Save"})).1);
    assert!(bot.desk.asked("preview").is_empty());
}

#[test]
fn successive_titles_use_separate_observations_and_approvals() {
    use super::kit::held;
    let rig = Rig::new();
    let press = |title: &str| rig.call_error(json!({"op":"act","button":title}));
    let mut root = held(&rig.desk.root);
    root["children"][0]["name"] = json!("Лимон");
    drop(root);
    assert!(!press("Лимон").1);
    let stale = json!({"op":"act","frame":"frame-1","selector":{"id":"b1"},"action":{"kind":"press"}});
    assert_eq!(rig.call(stale)["evidence"]["code"], "look_first");
    held(&rig.desk.root)["children"][2]["name"] = json!("Яблоко");
    assert!(!press("Яблоко").1);
    let acts = rig.desk.asked("act");
    assert_eq!(acts.len(), 2);
    assert_eq!(acts[0]["selector"]["id"], "b1");
    assert_eq!(acts[1]["selector"]["id"], "b3");
    assert_eq!(acts[1]["frame"], "frame-2");
}

#[test]
fn a_denied_follow_up_is_an_error_and_pause_retires_its_frame() {
    use std::sync::atomic::Ordering;
    let rig = Rig::new();
    assert_eq!(rig.call(json!({"op":"act","button":"Save"}))["ok"], true);
    rig.desk.yes.store(false, Ordering::SeqCst);
    assert!(rig.call_error(json!({"op":"act","button":"Save"})).1);
    assert_eq!(rig.desk.presses(), 1);
    assert_eq!(rig.call(json!({"op":"pause"}))["ok"], true);
    rig.desk.yes.store(true, Ordering::SeqCst);
    let old = json!({"op":"act","frame":"frame-2","selector":{"id":"b1"},"action":{"kind":"press"}});
    assert_eq!(rig.call(old)["evidence"]["code"], "look_first");
    assert_eq!(rig.desk.asked("act").len(), 2);
}

#[test]
fn pending_approval_blocks_dispatch_but_allows_stop() {
    let rig = Rig::new();
    let gate = rig.attended.threads().get(&rig.host.thread).unwrap().progress.gate.clone();
    let pending = gate.lock().unwrap();
    let refused = rig.call(json!({"op":"act","button":"Save"}));
    assert_eq!(refused["evidence"]["code"], "busy");
    assert!(rig.desk.asked("act").is_empty());
    assert_eq!(rig.call(json!({"op":"stop"}))["ok"], true);
    assert_eq!(rig.attended.frames_of(&rig.host.thread), 0);
    drop(pending);
}

fn example(kind: &str) -> Value {
    match kind {
        "press_key" => json!({"kind":kind,"chord":["Enter"]}),
        "wait" => json!({"kind":kind,"ms":100}),
        "scroll" => json!({"kind":kind,"delta":1}),
        "set_value" => json!({"kind":kind,"value":"Save"}),
        _ => json!({"kind":kind}),
    }
}
