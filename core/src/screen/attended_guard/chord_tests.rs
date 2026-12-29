use super::*;
use serde_json::json;

#[test]
fn unsafe_shortcuts_are_refused_even_below_the_agent_boundary() {
    let parse = |key| Action::parse(&json!({"kind":"key","keys":[key]}));
    for key in ["Cmd+Q", "command-tab", "meta+Space", "Ctrl+Alt+Del", "control-option-delete", "Alt-F4"] {
        assert!(parse(key).is_err(), "{key}");
    }
    assert_eq!(parse("return").unwrap().risk(), Some(Risk::Send));
    assert_eq!(parse("delete").unwrap().risk(), Some(Risk::Delete));
    assert_eq!(parse("backspace").unwrap().deletes_what_is_selected(true), Some(Risk::Delete));
}
