//! A replay after a fresh build: new identity, every step found afresh, every step as checked as an act of its own.

use super::fake::Element;
use super::lease::Recipe;
use super::rig::Rig;
use super::{Action, Authority, Caller, Event, Selector, Step};
use crate::unpoisoned::Locked as _;
use serde_json::{Value, json};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

const THREAD: &str = "thread-1";

fn code(reply: &Value) -> &str {
    reply["code"].as_str().unwrap_or("none")
}

fn replay(rig: &Rig, grant: &super::Grant, recipe: Option<Value>) -> Value {
    let mut request = json!({ "v": 1, "op": "replay", "lease": grant.lease, "window": grant.window, "generation": grant.generation });
    if let Some(recipe) = recipe {
        request["recipe"] = recipe;
    }
    rig.ask(&Rig::agent(THREAD), request)
}

fn field(name: &str) -> Value {
    json!({ "role": "textfield", "name": name })
}

/// A task worked in one build: Save is clicked, then Name is typed into. The window is then a fresh build, and the person lends it again.
fn after_a_fresh_build(rig: &Rig) -> super::Grant {
    let grant = rig.grant_for(THREAD, Authority::Do, 600_000);
    let seen = rig.look(THREAD, &grant);
    let clicked = rig.click(THREAD, &grant, &seen["frame"], "Save");
    assert_eq!(clicked["ok"], true, "{clicked}");
    let typed = rig.act(THREAD, &grant, &clicked["frame"], field("Name"), json!({ "kind": "type", "text": "hello" }));
    assert_eq!(typed["ok"], true, "{typed}");
    rig.fake.recreate();
    assert_eq!(code(&rig.look(THREAD, &grant)), "window_gone", "the old build's lease went with it");
    rig.grant_for(THREAD, Authority::Do, 600_000)
}

#[test]
fn what_was_worked_is_done_again_in_the_fresh_build_step_by_step() {
    let rig = Rig::new();
    let grant = after_a_fresh_build(&rig);
    let before = rig.controller.stats(THREAD).requests;
    let reply = replay(&rig, &grant, None);
    assert_eq!(reply["ok"], true, "{reply}");
    assert_eq!((reply["evidence"]["replayed"].clone(), reply["evidence"]["of"].clone()), (json!(2), json!(2)));
    assert_eq!(rig.fake.clicks(), ["Save", "Save"]);
    assert_eq!(rig.fake.typed(), vec![("Name".to_string(), "hello".to_string()); 2]);
    assert!(reply["tree"].is_null(), "what is on the screen now is for a look to say");
    assert_eq!(rig.controller.stats(THREAD).requests - before, 4, "a look and an act for each step");
    let told = format!("{:?}{}", rig.told(), rig.logged());
    assert!(!told.contains("hello"), "what was typed is not told: {told}");
}

#[test]
fn neither_a_complete_nor_a_partial_replay_adds_steps_to_the_next_build() {
    for missing in [false, true] {
        let rig = Rig::new();
        let grant = after_a_fresh_build(&rig);
        if missing {
            rig.fake.without("Name");
        }
        let first = replay(&rig, &grant, None);
        if missing {
            assert_eq!(code(&first), "not_found", "{first}");
            assert_eq!(first["evidence"]["replayed"], 1);
            rig.fake.add(Element::new("textfield", "Name"));
        } else {
            assert_eq!(first["ok"], true, "{first}");
        }
        rig.fake.recreate();
        assert_eq!(code(&rig.look(THREAD, &grant)), "window_gone");
        rig.fake.reverse();
        let fresh = rig.grant_for(THREAD, Authority::Do, 600_000);
        let again = replay(&rig, &fresh, None);
        assert_eq!(again["ok"], true, "{again}");
        assert_eq!(again["evidence"]["of"], 2, "{again}");
        assert_eq!(rig.fake.clicks(), ["Save", "Save", "Save"]);
        assert_eq!(rig.fake.typed(), vec![("Name".to_string(), "hello".to_string()); if missing { 2 } else { 3 }]);
    }
}

#[test]
fn the_old_identity_is_no_use_in_the_fresh_build() {
    let rig = Rig::new();
    let old = rig.grant_for(THREAD, Authority::Do, 600_000);
    let frame = rig.look(THREAD, &old)["frame"].clone();
    rig.click(THREAD, &old, &frame, "Save");
    rig.fake.recreate();
    assert_eq!(code(&rig.look(THREAD, &old)), "window_gone");
    let late = replay(&rig, &old, None);
    assert_eq!(code(&late), "window_gone", "{late}");
    assert_eq!(rig.fake.clicks(), ["Save"], "nothing was done to the new build");
    let new = rig.grant_for(THREAD, Authority::Do, 600_000);
    assert_ne!(new.generation, old.generation);
    assert_eq!(replay(&rig, &new, None)["ok"], true);
}

#[test]
fn a_step_is_found_afresh_and_a_missing_or_doubled_element_stops_the_replay_where_it_is() {
    let rig = Rig::new();
    let grant = after_a_fresh_build(&rig);
    rig.fake.add(Element::new("button", "Save"));
    let doubled = replay(&rig, &grant, None);
    assert_eq!(code(&doubled), "ambiguous", "{doubled}");
    assert_eq!(doubled["evidence"]["replayed"], 0);
    assert_eq!(rig.fake.clicks(), ["Save"], "nothing was done in the fresh build");
    // With the one that is meant said, the same step goes on.
    let said = json!([{ "selector": { "role": "button", "name": "Save", "nth": 1 }, "action": "click" }]);
    assert_eq!(replay(&rig, &grant, Some(said))["ok"], true);

    let rig = Rig::new();
    let grant = after_a_fresh_build(&rig);
    rig.fake.without("Save");
    let gone = replay(&rig, &grant, None);
    assert_eq!(code(&gone), "not_found", "{gone}");
    assert!(gone["reason"].as_str().is_some_and(|reason| reason.contains("stopped after 0 of 2 steps")), "{gone}");
    assert_eq!(rig.fake.clicks(), ["Save"]);
}

#[test]
fn an_element_worked_by_reference_is_kept_by_what_it_is() {
    let rig = Rig::new();
    let grant = rig.grant_for(THREAD, Authority::Do, 600_000);
    let seen = rig.look(THREAD, &grant);
    let by_ref = rig.act(THREAD, &grant, &seen["frame"], json!({ "ref": "e0" }), json!({ "kind": "click" }));
    assert_eq!(by_ref["ok"], true, "{by_ref}");
    rig.fake.recreate();
    rig.look(THREAD, &grant);
    rig.fake.reverse();
    let fresh = rig.grant_for(THREAD, Authority::Do, 600_000);
    let again = replay(&rig, &fresh, None);
    assert_eq!(again["ok"], true, "{again}");
    assert_eq!(rig.fake.clicks(), ["Save", "Save"], "e0 is another element now; the step is Save");
}

#[test]
fn the_agent_may_give_the_steps_and_they_are_not_places() {
    let rig = Rig::new();
    let grant = rig.grant_for(THREAD, Authority::Do, 600_000);
    let only = json!([{ "selector": { "role": "button", "name": "Delete" }, "action": { "kind": "click" } }]);
    assert_eq!(replay(&rig, &grant, Some(only))["ok"], true);
    assert_eq!(rig.fake.clicks(), ["Delete"]);
    let place = json!([{ "selector": { "x": 10, "y": 20 }, "action": "click" }]);
    assert_eq!(code(&replay(&rig, &grant, Some(place))), "coordinates");
    let nothing = replay(&rig, &grant, Some(json!([])));
    assert_eq!(code(&nothing), "not_found", "{nothing}");
    let too_many = Value::Array(vec![json!({ "selector": { "name": "Save" }, "action": "click" }); 33]);
    assert_eq!(code(&replay(&rig, &grant, Some(too_many))), "bad_request");
}

#[test]
fn a_thread_that_has_worked_nothing_has_nothing_to_replay() {
    let rig = Rig::new();
    let grant = rig.grant_for(THREAD, Authority::Do, 600_000);
    let reply = replay(&rig, &grant, None);
    assert_eq!(code(&reply), "not_found", "{reply}");
    rig.look(THREAD, &grant);
    assert_eq!(code(&replay(&rig, &grant, None)), "not_found", "looking is not working");
}

#[test]
fn a_replay_stops_at_a_risky_step_and_goes_on_from_the_persons_yes() {
    let rig = Rig::new();
    let grant = rig.grant_for(THREAD, Authority::Do, 600_000);
    let steps = json!([
        { "selector": { "role": "button", "name": "Save" }, "action": "click" },
        { "selector": { "role": "button", "name": "Delete" }, "action": "click" },
        { "selector": field("Name"), "action": { "kind": "type", "text": "after" } },
    ]);
    rig.needs_approval_for(&["Delete"]);
    let stopped = replay(&rig, &grant, Some(steps.clone()));
    assert_eq!(code(&stopped), "needs_approval", "{stopped}");
    assert_eq!(stopped["evidence"]["replayed"], 1);
    assert_eq!(rig.fake.clicks(), ["Save"], "the risky step was not done");
    let id = rig.question().expect("the person is asked");
    assert!(
        !rig.told().iter().any(|event| matches!(event, Event::Refused { code: super::Code::NeedsApproval, .. })),
        "a question is told as a question, not as a refusal too"
    );
    rig.controller.approve(THREAD, &id).expect("the person's yes");
    let rest = replay(&rig, &grant, Some(json!(steps.as_array().map(|steps| steps[1..].to_vec()))));
    assert_eq!(rest["ok"], true, "{rest}");
    assert_eq!(rig.fake.clicks(), ["Save", "Delete"]);
    assert_eq!(rig.fake.typed(), [("Name".to_string(), "after".to_string())]);
}

#[test]
fn a_hand_on_the_mouse_stops_a_replay_between_steps() {
    let rig = Rig::new();
    let grant = rig.grant_for(THREAD, Authority::Do, 600_000);
    let steps = json!([
        { "selector": { "role": "button", "name": "Save" }, "action": "click" },
        { "selector": { "role": "button", "name": "Delete" }, "action": "click" },
        { "selector": { "role": "button", "name": "Save" }, "action": "click" },
    ]);
    let asked = Arc::new(AtomicU32::new(0));
    let controller = Arc::clone(&rig.controller);
    *rig.during.locked() = Some(Arc::new(move || {
        if asked.fetch_add(1, Ordering::SeqCst) == 1 {
            controller.signal(super::Signal::ManualInput);
        }
    }));
    let reply = replay(&rig, &grant, Some(steps));
    assert_eq!(code(&reply), "paused", "{reply}");
    assert_eq!(reply["evidence"]["replayed"], 1);
    assert_eq!(rig.fake.clicks(), ["Save"], "the person's hand came first");
}

#[test]
fn a_bot_prepares_a_replay_and_a_lease_for_looking_does_not_do_one() {
    let rig = Rig::new();
    let grant = rig.grant_for(THREAD, Authority::View, 600_000);
    let steps = json!([{ "selector": { "name": "Save" }, "action": "click" }]);
    let view = replay(&rig, &grant, Some(steps.clone()));
    assert_eq!(code(&view), "view_only", "{view}");
    let request = json!({ "v": 1, "op": "replay", "lease": grant.lease, "window": grant.window, "generation": grant.generation, "recipe": steps });
    let bot = rig.ask(&super::Asker::new(THREAD, Caller::Bot), request);
    assert_eq!(code(&bot), "bot_prepares", "{bot}");
    assert!(rig.fake.clicks().is_empty());
}

#[test]
fn a_recipe_that_cannot_be_kept_whole_is_not_offered_and_does_not_show_what_was_typed() {
    let rig = Rig::new();
    let grant = rig.grant_for(THREAD, Authority::Do, 600_000);
    let mut frame = rig.look(THREAD, &grant)["frame"].clone();
    for _ in 0..=super::MOST_STEPS {
        let done = rig.click(THREAD, &grant, &frame, "Save");
        assert_eq!(done["ok"], true, "{done}");
        frame = rig.look(THREAD, &grant)["frame"].clone();
        rig.wait(1_000);
    }
    let reply = replay(&rig, &grant, None);
    assert_eq!(code(&reply), "not_found", "{reply}");
    assert!(reply["reason"].as_str().is_some_and(|reason| reason.contains("cannot be replayed from memory")), "{reply}");

    let mut recipe = Recipe::default();
    let step = Step { selector: Selector { name: Some("Name".to_string()), ..Selector::default() }, action: Action::Type("hunter2".to_string()) };
    recipe.keep(Some(step));
    assert!(!format!("{recipe:?}").contains("hunter2"), "{recipe:?}");
}
