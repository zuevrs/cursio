//! The form of a request of boundary v1: what it may say, and what it may not.

use super::super::request::{Kind, Op, Scope, read};
use serde_json::{Value, json};

fn act() -> Value {
    json!({
        "v": 1, "op": "act", "thread": "t", "lease": "l", "window": "w", "generation": "g", "frame": "f",
        "selector": { "role": "button", "name": "Save" },
        "action": { "kind": "press", "explain": "to keep the work" },
    })
}

/// The code of the refusal that a request gets, and the request must get one.
fn code(request: &Value) -> &'static str {
    match read(request) {
        Err(refused) => refused.code,
        Ok(read) => panic!("it was read: {read:?}"),
    }
}

fn with(mut request: Value, key: &str, value: Value) -> Value {
    request[key] = value;
    request
}

fn without(mut request: Value, key: &str) -> Value {
    if let Some(map) = request.as_object_mut() {
        map.remove(key);
    }
    request
}

#[test]
fn an_act_is_read_as_it_was_said() {
    let read = read(&act()).expect("an act of the form of v1 is read");
    assert_eq!((read.op, read.scope), (Op::Act, Scope::Window));
    assert_eq!((read.thread.as_str(), read.lease.as_deref(), read.frame.as_deref()), ("t", Some("l"), Some("f")));
    assert_eq!(read.selector.and_then(|selector| selector.name).as_deref(), Some("Save"));
    let action = read.action.expect("it has an action");
    assert_eq!((action.kind, action.explain.as_deref()), (Kind::Press, Some("to keep the work")));
}

#[test]
fn a_key_that_boundary_v1_does_not_name_is_refused_whatever_it_claims() {
    for key in ["approved", "consent", "trusted", "allow", "user_approved", "bot", "origin", "token", "x", "y"] {
        assert_eq!(code(&with(act(), key, json!(true))), "unknown_key", "{key}");
    }
}

#[test]
fn a_place_is_refused_in_a_selector_and_in_an_action() {
    for place in ["x", "y", "point", "bounds", "rect", "coordinates", "offset", "at", "position"] {
        let selector = json!({ "role": "button", (place): [1, 2] });
        assert_eq!(code(&with(act(), "selector", selector)), "place", "selector {place}");
        let action = json!({ "kind": "press", (place): [1, 2] });
        assert_eq!(code(&with(act(), "action", action)), "place", "action {place}");
    }
    assert_eq!(code(&with(act(), "selector", json!({ "colour": "red" }))), "unknown_key");
    assert_eq!(code(&with(act(), "selector", json!({}))), "malformed", "a selector says what the element is");
}

#[test]
fn an_opaque_word_is_short_printable_and_has_no_space() {
    for bad in [json!(""), json!("two words"), json!("a".repeat(129)), json!("caf\u{e9}"), json!(7), json!(null), json!("tab\t")] {
        for key in ["thread", "lease", "window", "generation", "frame"] {
            assert_eq!(code(&with(act(), key, bad.clone())), "malformed", "{key} {bad}");
        }
    }
    assert!(read(&with(act(), "thread", json!("a".repeat(128)))).is_ok());
}

#[test]
fn each_op_has_what_it_needs_and_a_pause_or_a_stop_needs_only_a_thread() {
    let preview = json!({ "v": 1, "op": "preview", "thread": "t", "lease": "l", "window": "w", "generation": "g" });
    assert!(read(&preview).is_ok());
    assert!(read(&with(preview.clone(), "scope", json!("display"))).is_ok());
    assert!(read(&without(preview.clone(), "window")).is_err(), "a window is leased");
    let display = with(without(preview.clone(), "window"), "scope", json!("display"));
    assert!(read(&display).is_ok(), "the display has no window");
    assert_eq!(code(&without(preview.clone(), "lease")), "malformed");
    assert_eq!(code(&without(preview.clone(), "generation")), "malformed");
    for op in ["pause", "stop"] {
        assert!(read(&json!({ "v": 1, "op": op, "thread": "t" })).is_ok(), "{op}");
    }
    assert_eq!(code(&json!({ "v": 1, "op": "stop" })), "malformed", "a thread is what a stop is about");
    assert_eq!(code(&json!({ "v": 1, "op": "resume", "thread": "t" })), "malformed");
    assert_eq!(code(&without(act(), "frame")), "malformed");
    assert_eq!(code(&without(act(), "selector")), "malformed");
    assert_eq!(code(&without(act(), "action")), "malformed");
    assert!(read(&with(act(), "op", json!("show"))).is_ok(), "show has no action to need, and takes the one it is given");
    assert_eq!(code(&without(with(act(), "op", json!("show")), "selector")), "malformed");
}

#[test]
fn a_picture_is_of_a_frame_and_a_frame_in_a_preview_is_for_a_picture() {
    let preview = json!({ "v": 1, "op": "preview", "thread": "t", "lease": "l", "window": "w", "generation": "g" });
    let picture = with(with(preview.clone(), "frame", json!("f")), "image", json!({ "max_side": 512, "max_bytes": 100000 }));
    assert!(read(&picture).is_ok());
    assert_eq!(code(&with(preview.clone(), "image", json!({}))), "look_first");
    assert_eq!(code(&with(preview.clone(), "frame", json!("f"))), "malformed");
    assert_eq!(code(&with(picture.clone(), "image", json!({ "max_side": -1 }))), "malformed");
    assert_eq!(code(&with(picture.clone(), "image", json!({ "format": "png" }))), "unknown_key");
}

#[test]
fn an_action_has_a_value_exactly_when_its_kind_takes_one() {
    for (kind, value) in [("set_value", "Ada"), ("select", "second"), ("scroll", "down")] {
        let ok = with(act(), "action", json!({ "kind": kind, "value": value }));
        assert!(read(&ok).is_ok(), "{kind}");
        assert_eq!(code(&with(act(), "action", json!({ "kind": kind }))), "malformed", "{kind} has no value");
    }
    for kind in ["press", "focus"] {
        assert!(read(&with(act(), "action", json!({ "kind": kind }))).is_ok(), "{kind}");
        assert_eq!(code(&with(act(), "action", json!({ "kind": kind, "value": "x" }))), "malformed", "{kind} takes none");
    }
    assert_eq!(code(&with(act(), "action", json!({ "kind": "drag" }))), "malformed");
}

#[test]
fn an_agent_has_no_key_to_press_and_no_word_that_stands_for_one() {
    // What an agent may do to an element is press, focus, set a value, select and scroll. A key of the keyboard is not among them, however it is called, and a key of the
    // action that would carry one is not read, whatever the kind.
    for kind in ["key", "keys", "keypress", "hotkey", "shortcut", "type", "click", "paste", "cut", "delete", "clear", "ctrl-h"] {
        for given in [json!({ "kind": kind }), json!({ "kind": kind, "value": "ctrl-h" })] {
            assert_eq!(code(&with(act(), "action", given.clone())), "malformed", "{given}");
        }
    }
    for kind in ["press", "focus", "set_value", "select", "scroll"] {
        let carried = json!({ "kind": kind, "value": "x", "keys": ["ctrl-h"] });
        assert_eq!(code(&with(act(), "action", carried)), "unknown_key", "{kind}");
    }
}

#[test]
fn text_that_cannot_be_seen_or_is_too_long_is_refused() {
    for hidden in ["\u{202e}evil", "zero\u{200b}width", "bell\u{7}", "cr\r", "bom\u{feff}"] {
        let action = json!({ "kind": "press", "explain": hidden });
        assert_eq!(code(&with(act(), "action", action)), "malformed", "{hidden:?}");
    }
    let long_explain = json!({ "kind": "press", "explain": "e".repeat(401) });
    assert_eq!(code(&with(act(), "action", long_explain)), "malformed");
    let long_name = json!({ "role": "button", "name": "n".repeat(201) });
    assert_eq!(code(&with(act(), "selector", long_name)), "malformed");
    let typed = json!({ "kind": "set_value", "value": "line one\nline two\tcolumn" });
    assert!(read(&with(act(), "action", typed)).is_ok(), "a text that is typed may have lines and tabs");
    let too_much = json!({ "kind": "set_value", "value": "v".repeat(2_001) });
    assert_eq!(code(&with(act(), "action", too_much)), "malformed");
}

#[test]
fn the_version_is_one_and_the_request_is_an_object() {
    for v in [json!(2), json!(0), json!("1"), json!(null), json!(1.5)] {
        assert_eq!(code(&with(act(), "v", v)), "version");
    }
    assert_eq!(code(&without(act(), "v")), "version");
    for not_an_object in [json!([]), json!("act"), json!(1), json!(null)] {
        assert_eq!(code(&not_an_object), "malformed");
    }
    assert_eq!(code(&with(act(), "op", json!("click"))), "malformed");
    assert_eq!(code(&with(act(), "scope", json!("screen"))), "malformed");
    assert_eq!(code(&with(act(), "selector", json!({ "role": "button", "index": 401 }))), "malformed");
}

#[test]
fn an_unknown_key_is_named_in_a_cleaned_and_short_word() {
    let mut request = act();
    request[format!("evil\u{202e}{}", "k".repeat(200))] = json!(1);
    match read(&request) {
        Err(refused) => assert!(refused.reason.chars().count() < 120 && !refused.reason.contains('\u{202e}'), "{}", refused.reason),
        Ok(read) => panic!("{read:?}"),
    }
}
