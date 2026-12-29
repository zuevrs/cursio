use super::super::{Attended, Origin, mcp};
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};

fn host(thread: &str) -> mcp::Host {
    mcp::Host { thread: thread.into(), lease: "share".into(), window: Some("window".into()), generation: "gen".into() }
}

fn press(adapter: &Attended, host: &mcp::Host, frame: &str, name: &str, observe: bool) -> (Value, bool) {
    let args = json!({"op":"act","frame":frame,"selector":{"role":"AXButton","name":name},
        "action":{"kind":"press"},"return_observation":observe});
    let call = mcp::call_with(adapter, host, &args);
    (serde_json::from_str(call["content"][0]["text"].as_str().unwrap()).unwrap(), call["isError"] == true)
}

#[test]
fn replacement_then_control_state_or_unrelated_update() {
    for outcome in ["disabled", "timer", "ambiguous"] {
        let confirmed = outcome == "disabled";
        let adapter = Attended::new();
        let calls = Arc::new(Mutex::new(Vec::new()));
        let log = calls.clone();
        adapter.connect(move |request: &Value| {
            let mut sent = log.lock().unwrap();
            let act = request["op"] == "act";
            assert!(act || request["op"] == "preview");
            assert!(request.get("image").is_none());
            sent.push(request.clone());
            let step = sent.iter().filter(|item| item["op"] == "act").count();
            let (name, id) = if step == 0 { ("Open", "old") } else { ("Apply", "new") };
            let mut reply = json!({"ok":true,"tree":{"frame":format!("f{}", sent.len()),"window":"window","generation":"gen",
                "root":{"id":"root","role":"window","children":[
                    {"id":id,"role":"AXButton","name":name,"enabled":!(confirmed && step == 2)},
                    {"id":"tick","role":"text","name":format!("tick-{step}")}
                ]}}});
            if act {
                if step == 2 && outcome == "ambiguous" {
                    reply["tree"]["root"]["children"] = json!([
                        {"id":"new","role":"AXButton","name":"Close"},
                        {"id":"other","role":"AXButton","name":"Close"}
                    ]);
                }
                reply["evidence"] = json!({"result":{"status":"changed","effect":"replaced"},"verified":true,"receipt":"private"});
            }
            reply
        });
        let owner = host("first");
        for thread in ["first", "second"] {
            adapter.bind(thread, "codex", &json!({"protocolVersion":1,"agentCapabilities":{"mcpCapabilities":{"http":true}}}), Origin::Person).unwrap();
        }
        let preview = || adapter.handle(&json!({"v":1,"thread":"first","op":"preview","lease":"share","window":"window","generation":"gen"}));
        let initial = preview();
        let (first, failed) = press(&adapter, &owner, initial["tree"]["frame"].as_str().unwrap(), "Open", true);
        assert!(!failed, "{first}");
        assert_eq!(first["evidence"]["result"]["effect"], "replaced");
        assert_eq!(first["evidence"]["step"], 1);
        assert_eq!(first["evidence"]["result"]["replacement"]["name"], "Apply");
        let fresh = first["tree"]["frame"].as_str().unwrap();
        assert!(press(&adapter, &owner, fresh, "Open", false).1);
        let (second, failed) = press(&adapter, &owner, fresh, "Apply", !confirmed);
        assert_eq!(second["ok"], true, "{second}");
        assert_eq!(second["evidence"]["step"], 2);
        assert_eq!(failed, !confirmed);
        assert!(second["evidence"].get("verified").is_none());
        assert!(second["evidence"].get("receipt").is_none());
        assert_eq!(second["evidence"]["result"]["effect"], if confirmed { "disabled" } else { "unverified" });
        let sent = calls.lock().unwrap().clone();
        assert_eq!(sent.len(), 4);
        assert_eq!(sent[1]["selector"]["id"], "old");
        assert_eq!(sent[3]["selector"]["id"], "new");
        assert_eq!(sent[3]["frame"], fresh);
        assert_eq!(adapter.counts().pictures, 0);
        if !confirmed {
            assert_eq!(second["evidence"]["next"], "stop_unverified");
            let again = preview();
            assert!(press(&adapter, &owner, again["tree"]["frame"].as_str().unwrap(), "Apply", false).1);
            assert_eq!(calls.lock().unwrap().len(), 5);
            let mut renewed = host("first");
            renewed.lease = "renewed".into();
            let observed = adapter.handle(&json!({"v":1,"thread":"first","op":"preview","lease":"renewed","window":"window","generation":"gen"}));
            let (recovered, _) = press(&adapter, &renewed, observed["tree"]["frame"].as_str().unwrap(), "Apply", false);
            assert_eq!(recovered["evidence"]["step"], 1, "{recovered}");
            let other = host("second");
            let other_frame = adapter.handle(&json!({"v":1,"thread":"second","op":"preview","lease":"share","window":"window","generation":"gen"}));
            let (independent, _) = press(&adapter, &other, other_frame["tree"]["frame"].as_str().unwrap(), "Apply", false);
            assert_eq!(independent["evidence"]["step"], 1);
            assert_eq!(calls.lock().unwrap().len(), 9);
        }
    }
}
