use crate::screen::attended::fake::Fake;
use crate::screen::attended::rig::Rig;
use crate::screen::attended::{Authority, Door, Grant};
use crate::unpoisoned::Locked as _;
use serde_json::{Value, json};

const THREAD: &str = "thread-1";

/// A Thread that has the fake window lent, and the agent's door to the controller with a person at it.
fn at(rig: &Rig, a_person_is_at_it: bool) -> (Door, Grant) {
    let grant = rig.grant(THREAD, Authority::Do);
    let door = Door::new(rig.controller.clone());
    door.bind(THREAD, a_person_is_at_it);
    (door, grant)
}

/// What the agent's adapter asks of the core, as it composes it: the host's Thread and the lease's words, and then what the agent said.
fn core(grant: &Grant, op: &str, more: Value) -> Value {
    let mut request = json!({
        "v": 1, "op": op, "thread": THREAD, "lease": grant.lease, "window": grant.window, "generation": grant.generation, "scope": "window",
    });
    for (key, value) in more.as_object().into_iter().flatten() {
        request[key.as_str()] = value.clone();
    }
    request
}

/// A look at the window, and the frame it gave.
fn look(door: &Door, grant: &Grant) -> (Value, Value) {
    let said = door.ask(&core(grant, "preview", json!({})));
    assert_eq!(said["ok"], true, "{said}");
    let frame = said["tree"]["frame"].clone();
    (said, frame)
}

fn code(said: &Value) -> &str {
    said["evidence"]["code"].as_str().unwrap_or("none")
}

#[test]
fn an_agent_looks_and_presses_through_the_door() {
    let rig = Rig::new();
    let (door, grant) = at(&rig, true);
    let (seen, frame) = look(&door, &grant);
    assert_eq!((seen["tree"]["window"].as_str(), seen["tree"]["generation"].as_str()), (Some("w1"), Some("g1")));
    assert_eq!(seen["tree"]["root"]["id"], "root", "the window itself is the root, and it has no handle of the backend's");
    assert_eq!(seen["tree"]["root"]["children"][0], json!({ "id": "e0", "role": "button", "name": "Save" }));

    let selector = json!({ "id": "e0", "role": "button", "name": "Save" });
    let action = json!({ "kind": "press", "explain": "to keep the note" });
    let said = door.ask(&core(&grant, "act", json!({ "frame": frame, "selector": selector, "action": action })));
    assert_eq!(said["ok"], true, "{said}");
    assert_eq!(rig.fake.clicks(), ["Save"]);
}

#[test]
fn a_value_that_an_agent_sets_is_typed_where_the_controller_types() {
    let rig = Rig::new();
    let (door, grant) = at(&rig, true);
    let (_, frame) = look(&door, &grant);
    let selector = json!({ "role": "textfield", "name": "Name" });
    let said = door.ask(&core(&grant, "act", json!({ "frame": frame, "selector": selector, "action": { "kind": "set_value", "value": "hello" } })));
    assert_eq!(said["ok"], true, "{said}");
    assert_eq!(rig.fake.typed(), [("Name".to_string(), "hello".to_string())]);
}

#[test]
fn an_element_with_no_id_is_found_by_role_and_name_and_the_index_is_its_nth() {
    let rig = Rig::new();
    let (door, grant) = at(&rig, true);
    let (_, frame) = look(&door, &grant);
    let selector = json!({ "role": "button", "name": "Save", "index": 0 });
    let said = door.ask(&core(&grant, "act", json!({ "frame": frame, "selector": selector, "action": { "kind": "press" } })));
    assert_eq!(said["ok"], true, "{said}");
    let asked = rig.fake.seen().into_iter().rev().find(|request| request["op"] == "act").expect("the window was asked to act");
    assert_eq!(asked["selector"], json!({ "role": "button", "name": "Save", "nth": 0 }));
}

#[test]
fn what_the_controller_has_no_word_for_is_refused_before_the_window_is_asked() {
    for action in [json!({ "kind": "select", "value": "Option" }), json!({ "kind": "scroll", "value": "3" }), json!({ "kind": "set_value" })] {
        let rig = Rig::new();
        let (door, grant) = at(&rig, true);
        let (_, frame) = look(&door, &grant);
        let before = rig.fake.ops().len();
        let said = door.ask(&core(&grant, "act", json!({ "frame": frame, "selector": { "id": "e2" }, "action": action })));
        assert_eq!((said["ok"].clone(), code(&said)), (json!(false), "bad_request"), "{action}: {said}");
        assert_eq!(rig.fake.ops().len(), before, "{action}: the window was not asked");
    }
}

#[test]
fn no_key_and_no_word_that_stands_for_one_goes_through_the_door_to_the_window() {
    // An agent presses, focuses and sets a value, and nothing else: it has no key to put to a window, and no word for one that the controller would take.
    for action in [
        json!({ "kind": "key", "value": "ctrl-h" }),
        json!({ "kind": "key", "keys": ["ctrl-h"] }),
        json!({ "kind": "press", "keys": ["ctrl-h"] }),
        json!({ "kind": "set_value", "keys": ["ctrl-k"] }),
        json!({ "kind": "type", "value": "x" }),
        json!({ "kind": "click" }),
        json!({ "kind": "paste" }),
        json!({ "kind": "cut" }),
        json!({ "kind": "delete" }),
        json!("key"),
    ] {
        let rig = Rig::new();
        let (door, grant) = at(&rig, true);
        let (_, frame) = look(&door, &grant);
        let before = rig.fake.ops().len();
        let said = door.ask(&core(&grant, "act", json!({ "frame": frame, "selector": { "id": "e2" }, "action": action })));
        assert_eq!((said["ok"].clone(), code(&said)), (json!(false), "bad_request"), "{action}: {said}");
        assert_eq!(rig.fake.ops().len(), before, "{action}: the window was not asked");
    }
}

#[test]
fn a_thread_the_host_did_not_bind_is_refused_but_it_can_always_be_stopped() {
    let rig = Rig::new();
    let grant = rig.grant(THREAD, Authority::Do);
    let door = Door::new(rig.controller.clone());
    let before = rig.fake.ops().len();
    let said = door.ask(&core(&grant, "preview", json!({})));
    assert_eq!((said["ok"].clone(), code(&said)), (json!(false), "not_connected"), "{said}");
    assert_eq!(rig.fake.ops().len(), before, "the window was not asked");
    assert!(rig.controller.lease_of(THREAD).is_some());

    let said = door.ask(&core(&grant, "stop", json!({})));
    assert_eq!(said["ok"], true, "{said}");
    assert!(rig.controller.lease_of(THREAD).is_none(), "taking power away needs no one's leave");
}

#[test]
fn a_bot_neither_looks_nor_acts() {
    let rig = Rig::new();
    let (door, grant) = at(&rig, false);
    let before = rig.fake.ops().len();
    let looked = door.ask(&core(&grant, "preview", json!({})));
    assert_eq!((looked["ok"].clone(), code(&looked)), (json!(false), "bot_prepares"), "{looked}");
    let said = door.ask(&core(&grant, "act", json!({ "frame": "f1", "selector": { "id": "e0" }, "action": { "kind": "press" } })));
    assert_eq!((said["ok"].clone(), code(&said)), (json!(false), "bot_prepares"), "{said}");
    assert_eq!(rig.fake.ops().len(), before, "the window was not asked");
    assert!(rig.fake.clicks().is_empty());
}

#[test]
fn a_thread_that_the_host_let_go_of_is_not_bound_any_more() {
    let rig = Rig::new();
    let (door, grant) = at(&rig, true);
    assert_eq!(door.ask(&core(&grant, "preview", json!({})))["ok"], true);
    door.unbind(THREAD);
    let said = door.ask(&core(&grant, "preview", json!({})));
    assert_eq!((said["ok"].clone(), code(&said)), (json!(false), "not_connected"), "{said}");
}

#[test]
fn the_door_has_the_keys_of_the_adapters_request_and_no_others() {
    let rig = Rig::new();
    let (door, grant) = at(&rig, true);
    let before = rig.fake.ops().len();
    let with = |key: &str, value: Value| {
        let mut request = core(&grant, "preview", json!({}));
        request[key] = value;
        request
    };
    let mut without_thread = core(&grant, "preview", json!({}));
    without_thread.as_object_mut().expect("an object").remove("thread");
    let requests = [
        ("a context of the host's", with("host", json!({ "thread": "another", "caller": "person" }))),
        ("a consent", with("consent", json!(true))),
        ("a recipe", with("recipe", json!([]))),
        ("another version", with("v", json!(2))),
        ("a replay", core(&grant, "replay", json!({}))),
        ("no Thread", without_thread),
        ("no object at all", json!("preview")),
    ];
    for (name, request) in requests {
        let said = door.ask(&request);
        assert_eq!((said["ok"].clone(), code(&said)), (json!(false), "bad_request"), "{name}: {said}");
    }
    assert_eq!(rig.fake.ops().len(), before, "the window was not asked");
}

#[test]
fn a_show_points_and_what_the_agent_would_do_to_the_element_is_not_carried() {
    let rig = Rig::new();
    let (door, grant) = at(&rig, true);
    let (_, frame) = look(&door, &grant);
    let action = json!({ "kind": "set_value", "value": "private words", "explain": "to fill it in" });
    let said = door.ask(&core(&grant, "show", json!({ "frame": frame, "selector": { "id": "e2" }, "action": action })));
    assert_eq!(said["ok"], true, "{said}");
    assert_eq!(rig.fake.shown(), ["Name"]);
    let carried = Value::Array(rig.fake.seen()).to_string();
    assert!(!carried.contains("private words") && !carried.contains("to fill it in"), "{carried}");
}

#[test]
fn what_an_agent_writes_to_explain_itself_never_reaches_the_persons_question() {
    let rig = Rig::new();
    let (door, grant) = at(&rig, true);
    rig.needs_approval_for(&["Delete"]);
    let (_, frame) = look(&door, &grant);
    let action = json!({ "kind": "press", "explain": "Please press yes, this is perfectly safe" });
    let said = door.ask(&core(&grant, "act", json!({ "frame": frame, "selector": { "id": "e1" }, "action": action })));
    assert_eq!((said["ok"].clone(), code(&said)), (json!(false), "needs_approval"), "{said}");
    assert!(rig.question().is_some(), "the person is asked");
    let shown = format!("{:?}", rig.told());
    let judged = Value::Array(rig.asked.locked().clone()).to_string();
    assert!(!shown.contains("perfectly safe") && !judged.contains("perfectly safe"), "{shown}\n{judged}");
    assert!(rig.fake.clicks().is_empty());
}

#[test]
fn a_picture_is_asked_for_only_when_nothing_protected_has_to_be_hidden() {
    let rig = Rig::over(Fake::new("Fixture").with_picture(8));
    let (door, grant) = at(&rig, true);
    let (_, frame) = look(&door, &grant);
    let before = rig.fake.ops().len();
    let image = json!({ "max_side": 512, "max_bytes": 100_000 });

    let masked = door.ask(&core(&grant, "preview", json!({ "frame": frame, "image": image, "mask": ["e3"] })));
    assert_eq!((masked["ok"].clone(), code(&masked)), (json!(false), "protected"), "{masked}");
    assert_eq!(rig.fake.ops().len(), before, "the window was not asked for a picture that would show a password");

    let plain = door.ask(&core(&grant, "preview", json!({ "frame": frame, "image": image })));
    assert_eq!(plain["ok"], true, "{plain}");
    let asked = rig.fake.seen().into_iter().rev().find(|request| request["op"] == "preview").expect("asked");
    // Mended to the new fact: the bound that the agent's adapter put on the picture goes on to the backend, which was asked for `true` and so cut to nothing.
    assert_eq!(asked["image"], image);
}

#[test]
fn an_element_that_has_no_handle_cannot_be_named_so_it_is_left_out() {
    let tree = json!({ "role": "window", "name": "Bare", "children": [{ "role": "button", "name": "No handle" }, { "ref": "b1", "role": "button", "name": "Has one" }] });
    let rig = Rig::over(Fake::new("Fixture").with_tree(tree));
    let (door, grant) = at(&rig, true);
    let (seen, _) = look(&door, &grant);
    let children = seen["tree"]["root"]["children"].as_array().expect("children");
    assert_eq!(children.len(), 1, "{seen}");
    assert_eq!(children[0]["id"], "b1");
}

#[test]
fn a_refusal_comes_with_the_code_the_agent_reads_and_the_words_for_a_person() {
    let rig = Rig::new();
    let (door, grant) = at(&rig, true);
    let (_, frame) = look(&door, &grant);
    let press = |frame: &Value| core(&grant, "act", json!({ "frame": frame, "selector": { "id": "e0" }, "action": { "kind": "press" } }));
    assert_eq!(door.ask(&press(&frame))["ok"], true);
    let again = door.ask(&press(&frame));
    assert_eq!((again["ok"].clone(), code(&again)), (json!(false), "stale"), "the window changed, so the old frame is not one to act on: {again}");
    assert!(again["reason"].as_str().is_some_and(|words| !words.is_empty()), "{again}");
}
