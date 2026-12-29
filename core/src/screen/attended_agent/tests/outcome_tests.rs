#[path = "kit.rs"]
mod kit;
use super::Core;
use self::kit::Rig;
use serde_json::{Value, json};

#[test]
fn failed_refresh_or_stale_tree_stops_even_a_fresh_named_lookup() {
    for status in ["unverified", "changed"] {
        let rig = Rig::new();
        let inner = rig.desk.core();
        rig.attended.connect(move |request: &Value| {
            let mut answer = inner.ask(request);
            if request["op"] == "act" {
                answer["evidence"]["result"] = json!({"status":status,"why":"refresh failed","code":"stale"});
                answer["tree"] = json!({"generation":"old"});
            }
            answer
        });
        let (sent, error) = rig.call_error(json!({"op":"act","button":"Save"}));
        assert!(error);
        assert_eq!(sent["ok"], true);
        let result = &sent["evidence"]["result"];
        assert!(result["why"].is_string());
        assert!(result.get("target").is_none());
        if status == "unverified" {
            assert_eq!(result["code"], "stale");
        }
        let (blocked, error) = rig.call_error(json!({"op":"act","button":"Save"}));
        assert!(error);
        assert_eq!(blocked["ok"], false);
        assert_eq!(rig.desk.asked("act").len(), 1);
        assert_eq!(rig.desk.presses(), 1);
    }
}
