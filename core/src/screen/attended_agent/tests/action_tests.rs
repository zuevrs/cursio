use super::super::{after, capabilities, mcp, request, scoped};
use crate::vendors::VendorId;
use serde_json::{Value, json};

fn read(action: Value) -> Result<request::Request, request::Refused> {
    let host = mcp::Host { thread:"t".into(), lease:"l".into(), window:Some("w".into()), generation:"g".into() };
    let args = json!({"op":"act","frame":"a","selector":{"id":"control"},"action":action});
    request::read(&mcp::compose(&host, &args)?)
}

#[test]
fn actions_are_bounded_and_authority_is_never_an_argument() {
    for (action, canonical) in [(json!({"kind":"press_key","chord":["Command","V"]}), "cmd+v"),
        (json!({"kind":"press_key","chord":["Return"]}), "enter"),
        (json!({"kind":"press_key","chord":["ArrowLeft"]}), "left"),
        (json!({"kind":"scroll","delta":-1}), "up"), (json!({"kind":"wait","ms":3000}), "3000")] {
        assert_eq!(read(action.clone()).unwrap().action.unwrap().value.as_deref(), Some(canonical));
        for key in ["approved", "host", "x", "point", "lease", "coordinates"] {
            let mut forged = action.clone();
            forged[key] = true.into();
            assert!(read(forged).is_err());
        }
    }
    for chord in [json!(["cmd","q"]), json!(["Cmd","Tab"]), json!(["Cmd","Space"]), json!(["Ctrl","Alt","Del"]),
        json!(["Alt","F4"]), json!(["ctrl+s"]), json!(["enter","tab"]), json!([]), json!([1])] {
        assert!(read(json!({"kind":"press_key","chord":chord})).is_err());
    }
    for action in [json!({"kind":"wait","ms":49}), json!({"kind":"wait","ms":3001}), json!({"kind":"wait","ms":50,"value":"1"}),
        json!({"kind":"scroll","delta":0}), json!({"kind":"scroll","delta":-2}), json!({"kind":"press","ms":50})] {
        assert!(read(action).is_err());
    }
}

#[test]
fn only_an_exact_readback_or_toggle_transition_confirms_the_action() {
    for (role, old, new, secret, expected) in [
        ("AXTextField", "", "Snow", false, "text_entered"), ("Edit", "", "Sno", false, "unverified"),
        ("Edit", "", "Snow ", false, "unverified"), ("Edit", "", "Snow", true, "unverified"),
        ("CheckBox", "0", "1", false, "toggled"), ("AXRadioButton", "0", "1", false, "toggled"),
        ("AXCheckBox", "1", "1", false, "unverified"), ("CheckBox", "1", "0", true, "unverified"),
    ] {
        let tree = |id: &str, value: &str| json!({"frame":id,"generation":"g","window":"w",
            "root":{"id":"control","name":"Title","role":role,"value":value,"focused":true,"secure":secret}});
        let (before, _) = scoped::scope(&tree("a",old), Some("w"), "g", request::Scope::Window).unwrap();
        let action = if matches!(role, "Edit" | "AXTextField") { json!({"kind":"set_value","value":"Snow"}) } else { json!({"kind":"press"}) };
        let request = read(action).unwrap();
        let reply = json!({"ok":true,"tree":tree("b",new),"evidence":{"result":{"status":"changed"}}});
        let observation = after::of(&reply, &request, Some(&before), &before.nodes[0], None);
        assert_eq!(observation.result["effect"], expected, "{role} {new}");
        if expected == "unverified" { assert_eq!(observation.result["status"], "unverified"); }
        if secret { assert!(observation.result["target"].get("value").is_none()); }
    }
}

#[test]
fn availability_requires_a_native_backend_and_a_supported_agent() {
    let available = cfg!(any(target_os = "macos", all(windows, feature = "windows-automation")));
    assert_eq!(capabilities::offered_here(VendorId::Codex), available);
    // Pi uses the same native backend gate as Codex.
    assert_eq!(capabilities::offered_here(VendorId::Pi), available);
}

#[test]
fn a_legacy_done_receipt_acknowledges_only_dispatch() {
    let rig = super::kit::Rig::new();
    let (frame, _) = rig.look();
    let (pressed, was_error) = rig.call_error(json!({
        "op": "act", "frame": frame, "selector": { "role": "button", "name": "Save" }, "action": { "kind": "press" }
    }));
    // Only the explicit legacy done receipt permits dispatch_only without verifying the effect.
    assert!(!was_error && pressed["ok"] == true, "{pressed}");
    assert_eq!(pressed["evidence"]["done"], "press", "{pressed}");
    assert_eq!(pressed["evidence"]["next"], "dispatch_only", "{pressed}");
    assert_eq!(pressed["effect"], "unverified", "{pressed}");
    assert_eq!(pressed["retryable"], false, "{pressed}");
    assert_eq!(rig.desk.presses(), 1);
}

#[test]
fn opposite_or_mixed_switch_readback_does_not_confirm_on() {
    assert!(read(json!({"kind":"press","expected_checked":"on"})).is_err());
    let request = read(json!({"kind":"press","expected_checked":true})).unwrap();
    let tree = |id: &str, value| json!({"frame":id,"generation":"g","window":"w",
        "root":{"id":"control","name":"Dark Mode","role":"AXSwitch","value":value}});
    let (before, _) = scoped::scope(&tree("a",1), Some("w"), "g", request::Scope::Window).unwrap();
    for new in [0, 2] {
        let reply = json!({"ok":true,"tree":tree("b",new),"evidence":{"result":{"status":"changed"}}});
        let observation = after::of(&reply, &request, Some(&before), &before.nodes[0], None);
        assert_eq!(observation.result["status"], "unverified");
    }
}
