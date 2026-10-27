//! What a window tells a program that applies the protocol's own events, which omp does (`tsp::events`), and when: the shapes are the
//! ones of `pi-wire/src/tsp.ts`, and the document is omp 18.13.0's Ask dialog as `omp_fixtures` has it.

use super::omp_fixtures::*;
use super::*;

/// The one message that a function of `events` wrote, read back.
fn told(bytes: Option<Vec<u8>>) -> Value {
    let all = said(&bytes.expect("the program is told"));
    assert_eq!(all.len(), 1, "one message: {all:?}");
    all.into_iter().next().unwrap()
}

/// A host that omp has queried, with its dialog in the composer's place.
fn with_dialog(dialog: Value) -> Tsp {
    let mut tsp = Tsp::new(SIZE, true);
    omp_query(&mut tsp);
    open_regions(&mut tsp);
    add_to(&mut tsp, "dock", dialog, 2);
    tsp
}

#[test]
fn a_program_that_lists_what_omp_lists_is_told_in_the_protocols_own_events() {
    let mut tsp = Tsp::new(SIZE, true);
    omp_query(&mut tsp);
    let opened = feed(&mut tsp, 'o', json!({ "id": "s:1", "mode": "inline" }));
    let [Native::Open(open)] = opened.native.as_slice() else { panic!("one surface opened: {:?}", opened.native) };
    assert_eq!(open.applies, ["edit", "undo", "send"], "the window is told what the program said");
    assert_eq!(window_of(&opened.native).hears(), Hears::Protocol);
    assert_eq!(window_of(&[tsp.snapshot()]).hears(), Hears::Protocol, "a window that looks later is told the same");
}

#[test]
fn a_program_that_lists_none_of_it_is_told_as_keys_and_one_that_lists_the_native_dialect_as_native() {
    let hears = |features: Value, listen: bool| {
        let mut tsp = Tsp::new(SIZE, true);
        let mut news = feed(&mut tsp, 'q', json!({ "q": "hello", "v": [1], "features": features })).native;
        news.extend(feed(&mut tsp, 'o', json!({ "id": "s:1", "mode": "inline", "listen": listen })).native);
        window_of(&news).hears()
    };
    // A reader of the older, smaller dialect says nothing of the kind: what a person does is the keys of its own screen.
    assert_eq!(hears(json!([]), true), Hears::Keys);
    assert_eq!(hears(json!(["x-other"]), true), Hears::Keys);
    // One that lists a part of it is told those events, and its own private dialect wins over them when it lists that.
    assert_eq!(hears(json!(["undo"]), true), Hears::Protocol);
    assert_eq!(hears(json!(["edit", "undo", "send", NATIVE]), true), Hears::Native);
    // A program that does not read what is said to it is told nothing as an event.
    assert_eq!(hears(json!(["edit", "undo", "send"]), false), Hears::Keys);
}

#[test]
fn only_the_three_names_that_are_looked_for_are_kept_once_each_in_their_own_order() {
    use super::events::applies_of;
    assert_eq!(applies_of(Some(&json!(["send", "x", "send", "edit", 5, null, "undo"]))), ["edit", "undo", "send"]);
    assert!(applies_of(Some(&Value::Array(vec![json!("a"); 5000]))).is_empty(), "a long list of other words is kept as nothing");
    assert!(applies_of(Some(&json!("edit"))).is_empty(), "a list that is no list");
    assert!(applies_of(None).is_empty());
}

#[test]
fn an_older_window_and_an_older_server_still_read_each_others_surfaces() {
    let old: Opened = serde_json::from_str(r#"{"id":"s:1","mode":"inline","listen":true,"ops":[]}"#).unwrap();
    assert!(old.applies.is_empty(), "a server that never said it: the window tells such a program as it did");
    let plain = Opened { id: "s:1".into(), mode: "inline".into(), listen: true, applies: Vec::new(), ops: Vec::new() };
    assert!(!serde_json::to_string(&plain).unwrap().contains("applies"), "and none is said where there is nothing to say");
    let omp = Opened { applies: vec!["edit".into()], ..plain };
    let sent = serde_json::to_string(&omp).unwrap();
    assert!(sent.contains(r#""applies":["edit"]"#), "{sent}");
    assert_eq!(serde_json::from_str::<Opened>(&sent).unwrap(), omp);
}

#[test]
fn a_click_on_a_button_of_omps_dialog_is_the_action_that_the_button_names() {
    let tsp = with_dialog(ask_in_dock("0", "option:0"));
    let surface = tsp.doc.live().expect("a surface");
    for (id, act) in [("ask/hide", "hide"), ("ask/note", "note"), ("ask/cancel", "cancel"), ("ask/submit", "submit")] {
        assert_eq!(told(events::pointer(surface, id, act)), json!({ "ev": "action", "sf": "s:1", "id": id, "act": act }));
    }
    // The hidden dialog is one row, with Show in it.
    let hidden = with_dialog(ask_hidden_in_dock());
    let surface = hidden.doc.live().expect("a surface");
    assert_eq!(told(events::pointer(surface, "ask/show", "show")), json!({ "ev": "action", "sf": "s:1", "id": "ask/show", "act": "show" }));
    // The message is the one the program reads: an escape, `tsp;e;`, JSON and the closer.
    let bytes = events::action("s:1", "ask/show", "show");
    assert!(bytes.starts_with(b"\x1b_tsp;e;{") && bytes.ends_with(b"\x1b\\"));
}

#[test]
fn the_acts_that_the_protocol_names_are_not_told_as_actions_and_a_node_that_is_gone_is_told_to_nobody() {
    let tsp = with_dialog(ask_in_dock("0", "option:0"));
    let surface = tsp.doc.live().expect("a surface");
    for act in ["toggle", "copy", "open", "zoom", "select", "activate"] {
        assert_eq!(events::pointer(surface, "ask/hide", act), None, "`{act}` is the terminal's or has an event of its own");
    }
    assert_eq!(events::pointer(surface, "ask/gone", "hide"), None, "a node that is not in the document");
}
