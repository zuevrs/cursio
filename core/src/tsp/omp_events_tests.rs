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
fn what_the_terminal_does_itself_is_never_told_as_an_action_and_a_node_that_is_gone_is_told_to_nobody() {
    let tsp = with_dialog(ask_in_dock("0", "option:0"));
    let surface = tsp.doc.live().expect("a surface");
    for act in ["copy", "open", "zoom"] {
        assert_eq!(events::pointer(surface, "ask/hide", act), None, "`{act}` is the terminal's own");
    }
    // `toggle` has an event of its own and is not the program's `action` either. `select` and `activate` are the events of a row of a
    // list, so a button that names them is no row and says nothing: the rows of a list are told by their own clicks (`row_clicked`).
    assert_eq!(told(events::pointer(surface, "ask/hide", "toggle"))["ev"], "toggle", "`toggle` is told as the event of its own");
    for act in ["select", "activate"] {
        assert_eq!(events::pointer(surface, "ask/hide", act), None, "`{act}` of a node that is no row of a list has no list to say it for");
    }
    assert_eq!(events::pointer(surface, "ask/gone", "hide"), None, "a node that is not in the document");
}

#[test]
fn a_click_on_an_answer_row_or_a_tab_of_omps_dialog_is_the_select_of_that_row_or_tab() {
    let tsp = with_dialog(ask_in_dock("0", "option:0"));
    let surface = tsp.doc.live().expect("a surface");
    assert_eq!(told(events::row_clicked(surface, "ask/q0", "ask/q0/option:1")), json!({ "ev": "select", "sf": "s:1", "id": "ask/q0", "item": "option:1" }));
    assert_eq!(told(events::row_clicked(surface, "ask/q0", "ask/q0/other"))["item"], "other", "the row of the free answer has the key omp gives it");
    assert_eq!(told(events::tab_clicked(surface, "ask/tabs", "submit")), json!({ "ev": "select", "sf": "s:1", "id": "ask/tabs", "item": "submit" }));
    assert_eq!(told(events::tab_clicked(surface, "ask/tabs", "1"))["item"], "1", "a tab is named by its own id");
    assert_eq!(events::row_clicked(surface, "ask/q9", "ask/q0/option:1"), None, "a list that is not in the document");
}

#[test]
fn a_strip_or_a_list_that_names_activate_is_told_as_activate_and_a_rows_own_key_names_it() {
    let mut tsp = Tsp::new(SIZE, true);
    omp_query(&mut tsp);
    open_regions(&mut tsp);
    let strip = json!({ "id": "strip", "k": "tabs", "p": { "active": "0", "actions": { "click": "activate" }, "items": [{ "id": "0", "label": "One" }, { "id": "1", "label": "Two" }] } });
    let roles = json!({ "id": "roles", "k": "list", "p": { "selected": null, "actions": { "click": "activate" } }, "c": [
        { "id": "roles/a", "k": "item", "p": { "label": "A" } },
        { "id": "roles/b", "k": "item", "p": { "label": "B", "key": "k-b" } }] });
    let pick = json!({ "id": "pick", "k": "list", "p": { "selected": "c" }, "c": [
        { "id": "pick.c", "k": "item", "p": { "label": "C" } },
        { "id": "z9", "k": "item", "p": { "label": "Z" } }] });
    for (at, node) in [strip, roles, pick].into_iter().enumerate() {
        add_to(&mut tsp, "main", node, 2 + at as u64);
    }
    let surface = tsp.doc.live().expect("a surface");
    assert_eq!(told(events::tab_clicked(surface, "strip", "1")), json!({ "ev": "activate", "sf": "s:1", "id": "strip", "item": "1" }));
    assert_eq!(told(events::row_clicked(surface, "roles", "roles/a")), json!({ "ev": "activate", "sf": "s:1", "id": "roles", "item": "a" }));
    assert_eq!(told(events::row_clicked(surface, "roles", "roles/b"))["item"], "k-b", "the row's own key wins over the end of its id");
    // A list that names nothing is a select, whichever mark ends the id of a row, and a row that is not named under its list by its whole id.
    assert_eq!(told(events::row_clicked(surface, "pick", "pick.c")), json!({ "ev": "select", "sf": "s:1", "id": "pick", "item": "c" }));
    assert_eq!(told(events::row_clicked(surface, "pick", "z9"))["item"], "z9");
}

#[test]
fn what_folds_is_told_with_what_it_becomes_and_a_row_that_names_select_is_told_for_its_list() {
    let mut tsp = with_dialog(ask_in_dock("0", "option:0"));
    let folds = |collapsed: bool| json!({ "id": format!("tool{collapsed}"), "k": "card", "p": { "collapsed": collapsed, "actions": { "click": "toggle" } } });
    add_to(&mut tsp, "main", folds(false), 3);
    add_to(&mut tsp, "main", folds(true), 4);
    let surface = tsp.doc.live().expect("a surface");
    assert_eq!(told(events::pointer(surface, "toolfalse", "toggle")), json!({ "ev": "toggle", "sf": "s:1", "id": "toolfalse", "collapsed": true }));
    assert_eq!(told(events::pointer(surface, "tooltrue", "toggle"))["collapsed"], false);
    assert_eq!(told(events::pointer(surface, "ask/q0/option:2", "select")), json!({ "ev": "select", "sf": "s:1", "id": "ask/q0", "item": "option:2" }));
    assert_eq!(told(events::pointer(surface, "ask/q0/option:2", "activate"))["ev"], "activate");
    assert_eq!(events::pointer(surface, "main", "select"), None, "a node that is under the surface itself is no row of a list");
}

/// A node that names `select` or `activate` and is no row of a list (a strip, the list itself, an item that stands alone) is wrapped in
/// a clickable element like any node that names a click (`pointing`) and has no choice to tell: told as a row of whatever holds it, it
/// would be a `select` in a place that is no list.
#[test]
fn the_click_on_the_whole_of_a_strip_or_a_list_that_names_select_says_nothing_for_its_rows_were_told() {
    let mut tsp = with_dialog(ask_in_dock("0", "option:0"));
    let lone = json!({ "id": "lone", "k": "item", "p": { "label": "A row on its own", "actions": { "click": "select" } } });
    add_to(&mut tsp, "main", lone, 3);
    let surface = tsp.doc.live().expect("a surface");
    assert_eq!(events::pointer(surface, "ask/tabs", "select"), None, "a strip is no row");
    assert_eq!(events::pointer(surface, "ask/q0", "activate"), None, "nor is the list that the rows are in");
    assert_eq!(events::pointer(surface, "lone", "select"), None, "a row that is in no list is chosen from no list");
    assert!(events::pointer(surface, "ask/q0/option:1", "select").is_some(), "a row of the list still is");
}

#[test]
fn a_focus_a_prompt_and_an_edit_are_the_messages_the_protocol_has_for_them() {
    assert_eq!(said(&events::focus("s:1", "composer")), [json!({ "ev": "focus", "sf": "s:1", "id": "composer" })]);
    assert_eq!(said(&events::send("s:1", "composer", "hello\nworld")), [json!({ "ev": "send", "sf": "s:1", "id": "composer", "text": "hello\nworld" })]);
    let edit = Input::Edit { id: "composer".into(), at: 2, removed: 1, inserted: "xy".into(), text: "abxyd".into(), cursor: 4, anchor: 4 };
    let sent = events::edit("s:1", &edit, 5).expect("an edit is told");
    assert_eq!(said(&sent), [json!({ "ev": "edit", "sf": "s:1", "id": "composer", "from": 2, "to": 3, "text": "xy", "cursor": 4, "len": 5 })]);
    // Nothing but an edit is one.
    assert_eq!(events::edit("s:1", &Input::Key { key: "a".into(), mods: Vec::new(), text: None }, 0), None);
}

#[test]
fn only_a_program_that_listed_a_feature_and_reads_what_is_said_is_told_that_kind_of_event() {
    let applies = |features: Value, listen: bool| {
        let mut tsp = Tsp::new(SIZE, true);
        feed(&mut tsp, 'q', json!({ "q": "hello", "v": [1], "features": features }));
        feed(&mut tsp, 'o', json!({ "id": "s:1", "mode": "inline", "listen": listen }));
        let window = window_of(&[tsp.snapshot()]);
        (window.applies("edit"), window.applies("undo"), window.applies("send"))
    };
    assert_eq!(applies(json!(["edit", "undo", "send"]), true), (true, true, true));
    assert_eq!(applies(json!(["send"]), true), (false, false, true));
    assert_eq!(applies(json!([]), true), (false, false, false));
    assert_eq!(applies(json!(["edit", "undo", "send"]), false), (false, false, false), "it reads nothing that is said to it");
    assert!(!Doc::default().applies("edit"), "a window with no surface says no");
}
