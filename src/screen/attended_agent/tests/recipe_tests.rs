//! A recipe of what was done in a Thread, made of what the elements are and never of where they were, and run in the window of another build after a new look.

use super::super::Origin;
use super::super::recipe::MOST_STEPS;
use super::super::request::PLACES;
use super::kit::{Rig, THREAD, held};
use serde_json::{Value, json};

fn code(answer: &Value) -> &str {
    answer["evidence"]["code"].as_str().unwrap_or("")
}

/// Acts as an agent that looks first, for each of `acts` (a selector and an action).
fn do_acts(rig: &Rig, acts: &[(Value, Value)]) {
    for (selector, action) in acts {
        let (frame, _) = rig.look();
        let said = rig.call(json!({ "op": "act", "frame": frame, "selector": selector, "action": action }));
        assert_eq!(said["ok"], true, "{selector} {action}: {said}");
    }
}

fn recipe(rig: &Rig) -> Value {
    let said = rig.call(json!({ "op": "replay" }));
    assert_eq!(said["ok"], true, "{said}");
    said["evidence"]["recipe"].clone()
}

fn three_acts() -> Vec<(Value, Value)> {
    vec![
        (json!({ "role": "button", "name": "Save" }), json!({ "kind": "press" })),
        (json!({ "role": "textfield", "name": "Name" }), json!({ "kind": "set_value", "value": "Grace" })),
        (json!({ "id": "b5" }), json!({ "kind": "press" })),
    ]
}

#[test]
fn a_recipe_says_what_each_step_was_done_to_and_never_where() {
    let rig = Rig::new();
    do_acts(&rig, &three_acts());
    let made = recipe(&rig);
    let steps = made["steps"].as_array().cloned().unwrap_or_default();
    assert_eq!(steps.len(), 3);
    assert_eq!(steps[0], json!({ "n": 1, "selector": { "role": "button", "name": "Save" }, "action": { "kind": "press" } }));
    assert_eq!(steps[1], json!({ "n": 2, "selector": { "role": "textfield", "name": "Name" }, "action": { "kind": "set_value", "value": "Grace" } }));
    assert_eq!(steps[2], json!({ "n": 3, "selector": { "role": "button", "name": "Cancel", "index": 1 }, "action": { "kind": "press" } }), "the second of two that are alike");
    let text = made.to_string();
    for word in PLACES.iter().chain(&["b1", "b5", "f1", "id"]) {
        assert!(!text.contains(&format!("\"{word}\"")), "{word} is in a recipe, as a key or as a value: {text}");
    }
    assert_eq!((made["version"].clone(), made["unnamed"].clone(), made["let_go"].clone()), (json!(1), json!(0), json!(0)));
    assert!(made["needs"].as_array().is_some_and(|needs| needs.len() == 3));
    assert!(rig.desk.asked("replay").is_empty(), "making a recipe asks nothing of the window");
    assert_eq!(rig.attended.frames_of(THREAD), 0, "what was looked at is let go of");
}

#[test]
fn a_recipe_is_run_in_the_window_of_a_new_build_after_a_new_look() {
    let mut rig = Rig::new();
    do_acts(&rig, &three_acts());
    assert_eq!(rig.desk.presses(), 1);
    let made = recipe(&rig);

    // The code was fixed and a fresh build runs in a window of its own: the host gives it a new generation and a new window.
    rig.new_build("gen-2", "window-2");
    let step = &made["steps"][0];
    let old = rig.call(json!({ "op": "act", "frame": "frame-1", "selector": step["selector"], "action": step["action"] }));
    assert_eq!(code(&old), "look_first", "the frame of the old build was let go of when the recipe was made: a look comes first");
    assert_eq!(rig.desk.presses(), 1);

    // Every step consumes its observation, including when replaying on another build.
    for step in made["steps"].as_array().cloned().unwrap_or_default() {
        let (fresh, tree) = rig.look();
        assert_eq!(tree["generation"], "gen-2");
        let said = rig.call(json!({ "op": "act", "frame": fresh, "selector": step["selector"], "action": step["action"] }));
        assert_eq!(said["ok"], true, "{step}: {said}");
    }
    assert_eq!(rig.desk.presses(), 2, "Save was pressed again, found by what it is");
    assert_eq!(held(&rig.desk.typed).len(), 2);
    let again = recipe(&rig);
    assert_eq!(again["steps"].as_array().map(Vec::len), Some(6), "what was run is kept too");
}

#[test]
fn a_step_that_the_new_build_cannot_find_is_refused_and_not_guessed() {
    let mut rig = Rig::new();
    do_acts(&rig, &three_acts());
    let made = recipe(&rig);
    rig.new_build("gen-2", "window-2");
    *held(&rig.desk.root) = json!({ "id": "r", "role": "window", "name": "Changed", "children": [
        { "id": "n1", "role": "button", "name": "Store" },
        { "id": "n2", "role": "button", "name": "Cancel" },
    ] });
    let (frame, _) = rig.look();
    let step = |n: usize| made["steps"][n].clone();
    let said = rig.call(json!({ "op": "act", "frame": frame, "selector": step(0)["selector"], "action": step(0)["action"] }));
    assert_eq!(code(&said), "no_match", "Save is not in this build, and Store is not guessed for it");
    let said = rig.call(json!({ "op": "act", "frame": frame, "selector": step(2)["selector"], "action": step(2)["action"] }));
    assert_eq!(code(&said), "no_match", "there is one Cancel now and the step says the second");
    assert_eq!(rig.desk.presses(), 1);
}

#[test]
fn an_unnamed_step_blocks_export_of_the_suffix() {
    let rig = Rig::new();
    *held(&rig.desk.root) = json!({ "id": "r", "role": "window", "name": "W", "children": [
        { "id": "u1", "role": "button" },
        { "id": "b1", "role": "button", "name": "Save" },
    ] });
    do_acts(&rig, &[(json!({ "id": "u1" }), json!({ "kind": "press" })), (json!({ "id": "b1" }), json!({ "kind": "press" }))]);
    let answer = rig.call(json!({ "op": "replay" }));
    assert_eq!(code(&answer), "unverified");
    assert!(answer["evidence"].get("recipe").is_none());
}

#[test]
fn nothing_done_is_nothing_to_replay_and_a_step_that_was_not_carried_out_is_not_kept() {
    let rig = Rig::new();
    assert_eq!(code(&rig.call(json!({ "op": "replay" }))), "nothing_done");
    rig.desk.yes.store(false, std::sync::atomic::Ordering::SeqCst);
    let (frame, _) = rig.look();
    let said = rig.call(json!({ "op": "act", "frame": frame, "selector": { "id": "b1" }, "action": { "kind": "press" } }));
    assert_eq!(said["ok"], false);
    let shown = rig.call(json!({ "op": "show", "frame": frame, "selector": { "id": "b1" } }));
    assert_eq!(shown["ok"], true);
    assert_eq!(code(&rig.call(json!({ "op": "replay" }))), "nothing_done", "a no from the person and a pointing are not steps");
}

#[test]
fn a_bot_may_ask_for_a_recipe_and_there_is_none_to_make() {
    let rig = Rig::of(Origin::Bot, true);
    assert_eq!(code(&rig.call(json!({ "op": "replay" }))), "nothing_done");
}

#[test]
fn a_recording_that_lost_its_prefix_cannot_be_exported() {
    let rig = Rig::new();
    let mut acts = vec![(json!({ "id": "b3" }), json!({ "kind": "press" })); 3];
    acts.extend(vec![(json!({ "id": "b1" }), json!({ "kind": "press" })); MOST_STEPS]);
    do_acts(&rig, &acts);
    let answer = rig.call(json!({ "op": "replay" }));
    assert_eq!(code(&answer), "unverified");
    assert!(answer["evidence"].get("recipe").is_none());
}
