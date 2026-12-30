//! What an agent is given of the screen: the tree cut to its bounds, nothing protected or placed in it, a picture only when asked for after the tree, and a
//! budget of looks and pictures for one yes.

use super::rig::Rig;
use super::{Authority, Event, Grant, MOST_IMAGE_BYTES, MOST_IMAGES, MOST_LOOKS_PER_MINUTE, Scope, Stats};
use crate::screen::tree::{MOST_ELEMENT_TEXT, MOST_TREE_DEPTH, MOST_TREE_ELEMENTS};
use serde_json::{Value, json};

const THREAD: &str = "thread-1";

fn code(reply: &Value) -> &str {
    reply["code"].as_str().unwrap_or("none")
}

fn count(node: &Value) -> usize {
    1 + node["children"].as_array().map_or(0, |children| children.iter().map(count).sum())
}

fn depth(node: &Value) -> usize {
    1 + node["children"].as_array().map_or(0, |children| children.iter().map(depth).max().unwrap_or(0))
}

/// A look with a picture of the screen it holds, asked for after the tree.
fn picture(rig: &Rig, grant: &Grant, frame: &Value) -> Value {
    rig.ask(
        &Rig::agent(THREAD),
        json!({ "v": 1, "op": "preview", "lease": grant.lease, "window": grant.window, "generation": grant.generation, "frame": frame, "image": true }),
    )
}

fn over(fake: super::fake::Fake) -> (Rig, Grant) {
    let rig = Rig::over(fake);
    let grant = rig.grant_for(THREAD, Authority::Do, 600_000);
    (rig, grant)
}

#[test]
fn the_tree_is_cut_at_the_bounds_of_the_tree_command_and_says_what_was_left_out() {
    let wide: Vec<Value> = (0..500).map(|at| json!({ "role": "button", "name": format!("b{at}") })).collect();
    let mut deep = json!({ "role": "group", "name": "bottom" });
    for level in 0..20 {
        deep = json!({ "role": "group", "name": format!("level {level}"), "children": [deep] });
    }
    for (name, tree) in [
        ("wide", json!({ "role": "window", "name": "W", "children": wide })),
        ("deep", json!({ "role": "window", "name": "D", "children": [deep] })),
    ] {
        let (rig, grant) = over(super::fake::Fake::new("Fixture").with_tree(tree));
        let reply = rig.look(THREAD, &grant);
        assert_eq!(reply["ok"], true, "{reply}");
        assert!(count(&reply["tree"]) <= MOST_TREE_ELEMENTS, "{name}: {} elements", count(&reply["tree"]));
        assert!(depth(&reply["tree"]) <= MOST_TREE_DEPTH, "{name}: {} deep", depth(&reply["tree"]));
        assert!(format!("{}", reply["tree"]).contains("\"omitted\""), "{name}: what was left out is counted");
    }
    let (rig, grant) = over(super::fake::Fake::new("Fixture").with_tree(json!({ "role": "window", "name": "W", "children": [{ "role": "button", "name": "Save" }] })));
    let reply = rig.look(THREAD, &grant);
    assert_eq!(reply["tree"]["children"][0]["name"], "Save");
    assert!(reply["tree"].get("omitted").is_none(), "a tree that fits is given whole");
}

#[test]
fn a_protected_field_gives_no_value_and_no_element_gives_a_place() {
    let tree = json!({ "role": "window", "name": "W", "frame": { "x": 1, "y": 2 }, "children": [
        { "role": "AXSecureTextField", "name": "Password", "value": "hunter2", "frame": [1, 2, 3, 4] },
        { "role": "textfield", "name": "Pin", "secure": true, "text": "1234", "attributes": { "value": "1234", "kind": "pin" } },
        { "role": "textfield", "subrole": "AXSecureTextField", "name": "Old", "contents": "old secret" },
        { "role": "textfield", "name": "Name", "value": "Ada", "rect": { "x": 5 }, "bounds": [1], "position": { "x": 1 } },
    ] });
    let (rig, grant) = over(super::fake::Fake::new("Fixture").with_tree(tree));
    let reply = rig.look(THREAD, &grant);
    let given = reply["tree"].to_string();
    for secret in ["hunter2", "1234", "old secret"] {
        assert!(!given.contains(secret), "{secret} is not given: {given}");
    }
    assert_eq!(reply["tree"]["children"][0]["name"], "Password", "what the field is called is not secret");
    assert_eq!(reply["tree"]["children"][1]["attributes"]["kind"], "pin");
    assert_eq!(reply["tree"]["children"][3]["value"], "Ada", "an ordinary field keeps its value");
    for place in ["\"frame\"", "\"rect\"", "\"bounds\"", "\"position\""] {
        assert!(!given.contains(place), "no place is given ({place}): {given}");
    }
}

#[test]
fn a_long_word_of_the_screen_is_cut() {
    let tree = json!({ "role": "window", "name": "x".repeat(5_000), "children": [{ "role": "text", "name": "ok", "value": "y".repeat(5_000) }] });
    let (rig, grant) = over(super::fake::Fake::new("Fixture").with_tree(tree));
    let reply = rig.look(THREAD, &grant);
    assert_eq!(reply["tree"]["name"].as_str().map(str::len), Some(MOST_ELEMENT_TEXT));
    assert_eq!(reply["tree"]["children"][0]["value"].as_str().map(str::len), Some(MOST_ELEMENT_TEXT));
}

#[test]
fn the_person_sees_where_the_element_is_and_the_agent_does_not() {
    let rig = Rig::new();
    let grant = rig.grant(THREAD, Authority::Do);
    let frame = rig.look(THREAD, &grant)["frame"].clone();
    let with_target = rig.ask(
        &Rig::agent(THREAD),
        json!({ "v": 1, "op": "preview", "lease": grant.lease, "window": grant.window, "generation": grant.generation, "selector": { "role": "button", "name": "Save" } }),
    );
    assert_eq!(with_target["evidence"]["target"]["name"], "Save", "{with_target}");
    assert!(with_target["evidence"]["target"].get("rect").is_none(), "the agent names an element by what it is: {with_target}");
    let shown = rig.ask(
        &Rig::agent(THREAD),
        json!({ "v": 1, "op": "show", "lease": grant.lease, "window": grant.window, "generation": grant.generation, "frame": frame,
            "selector": { "role": "button", "name": "Save" } }),
    );
    assert_eq!(shown["ok"], true, "{shown}");
    let rect = rig.told().into_iter().find_map(|event| match event {
        Event::Pointed { target, .. } => target.rect,
        _ => None,
    });
    assert_eq!(rect.map(|rect| (rect.x, rect.y, rect.w, rect.h)), Some((10.0, 20.0, 80.0, 24.0)), "the highlight has its place");
}

#[test]
fn a_picture_that_was_not_asked_for_is_not_given() {
    let (rig, grant) = over(super::fake::Fake::new("Fixture").with_picture(100));
    let reply = rig.look(THREAD, &grant);
    assert_eq!(reply["ok"], true, "{reply}");
    assert!(reply["evidence"].get("image").is_none(), "{reply}");
    assert_eq!(reply["evidence"]["image_dropped"], "no picture was asked for");
    assert_eq!(rig.controller.stats(THREAD).images, 0);
}

#[test]
fn a_picture_is_asked_for_after_the_tree_and_is_only_a_picture() {
    let (rig, grant) = over(super::fake::Fake::new("Fixture").with_picture(100));
    let first = rig.look(THREAD, &grant);
    assert!(first["tree"].is_object(), "the tree comes first");
    let got = picture(&rig, &grant, &first["frame"]);
    assert_eq!(got["ok"], true, "{got}");
    assert_eq!(got["evidence"]["image"]["mime"], "image/png");
    assert_eq!(got["evidence"]["image"]["data"].as_str().map(str::len), Some(100));
    assert_eq!(got["evidence"]["image"]["width"], 4);
    assert!(got["evidence"]["image"].get("note").is_none(), "nothing rides along with a picture: {got}");
    assert!(got["tree"].is_object(), "the tree is given with it");
    assert_eq!(rig.controller.stats(THREAD).images, 1);
    let again = picture(&rig, &grant, &got["frame"]);
    assert_eq!((again["ok"].clone(), code(&again)), (json!(false), "budget"), "one picture of a screen: {again}");
    assert_eq!(rig.controller.stats(THREAD).images, 1);
}

#[test]
fn a_picture_is_of_the_screen_the_agent_last_saw() {
    let (rig, grant) = over(super::fake::Fake::new("Fixture").with_picture(10));
    let seen = rig.look(THREAD, &grant);
    rig.fake.change();
    let late = picture(&rig, &grant, &seen["frame"]);
    assert_eq!(code(&late), "stale", "{late}");
    // The same word to say it, with another frame that is not the one the host gave out.
    let other = picture(&rig, &grant, &json!("f99"));
    assert_eq!(code(&other), "stale", "{other}");
    assert_eq!(rig.controller.stats(THREAD).images, 0);
    // A first look has no frame to hold, so it cannot ask for a picture.
    let first = rig.ask(
        &Rig::agent(THREAD),
        json!({ "v": 1, "op": "preview", "lease": grant.lease, "window": grant.window, "generation": grant.generation, "image": true }),
    );
    assert_eq!(code(&first), "bad_request", "{first}");
    // Only a look takes a picture.
    for op in ["show", "act"] {
        let wrong = rig.ask(
            &Rig::agent(THREAD),
            json!({ "v": 1, "op": op, "lease": grant.lease, "window": grant.window, "generation": grant.generation, "frame": seen["frame"],
                "selector": { "name": "Save" }, "action": { "kind": "click" }, "image": true }),
        );
        assert_eq!(code(&wrong), "bad_request", "{op}: {wrong}");
    }
    let not_a_flag = rig.ask(&Rig::agent(THREAD), json!({ "v": 1, "op": "preview", "lease": grant.lease, "window": grant.window, "generation": grant.generation, "image": "yes" }));
    assert_eq!(code(&not_a_flag), "bad_request", "{not_a_flag}");
}

#[test]
fn twelve_local_checks_leave_all_remote_offers_and_refunds_available() {
    let (rig, grant) = over(super::fake::Fake::new("Fixture").with_picture(10));
    for _ in 0..12 {
        let frame = rig.look(THREAD, &grant)["frame"].clone();
        let reply = crate::screen::attended_agent::mcp::local_read(|| picture(&rig, &grant, &frame));
        assert_eq!(reply["ok"], true, "{reply}");
        assert!(reply["evidence"]["receipt"].is_null());
        rig.fake.change();
    }
    let used = rig.controller.stats(THREAD);
    assert_eq!((used.images, used.images_given_back), (0, 0));
    for _ in 0..MOST_IMAGES {
        let frame = rig.look(THREAD, &grant)["frame"].clone();
        assert_eq!(picture(&rig, &grant, &frame)["ok"], true);
        rig.fake.change();
    }
    let frame = rig.look(THREAD, &grant)["frame"].clone();
    assert_eq!(code(&picture(&rig, &grant, &frame)), "budget");
}

#[test]
fn a_yes_has_so_many_pictures_and_a_new_yes_has_as_many_again() {
    let (rig, grant) = over(super::fake::Fake::new("Fixture").with_picture(10));
    let mut frame = rig.look(THREAD, &grant)["frame"].clone();
    for given in 1..=MOST_IMAGES {
        let got = picture(&rig, &grant, &frame);
        assert_eq!(got["ok"], true, "picture {given}: {got}");
        rig.fake.change();
        frame = rig.look(THREAD, &grant)["frame"].clone();
    }
    let over = picture(&rig, &grant, &frame);
    assert_eq!(code(&over), "budget", "{over}");
    assert_eq!(rig.controller.stats(THREAD).images, MOST_IMAGES);
    rig.ask(&Rig::person(), json!({ "v": 1, "op": "stop" }));
    let grant = rig.grant_for(THREAD, Authority::Do, 600_000);
    let frame = rig.look(THREAD, &grant)["frame"].clone();
    assert_eq!(picture(&rig, &grant, &frame)["ok"], true, "the new yes has its own pictures");
}

#[test]
fn a_picture_that_is_too_large_is_dropped_and_not_counted() {
    let (rig, grant) = over(super::fake::Fake::new("Fixture").with_picture(MOST_IMAGE_BYTES + 1));
    let frame = rig.look(THREAD, &grant)["frame"].clone();
    let got = picture(&rig, &grant, &frame);
    assert_eq!(got["ok"], true, "the look itself is given: {got}");
    assert!(got["evidence"].get("image").is_none());
    assert_eq!(got["evidence"]["image_dropped"], "the picture is too large");
    assert_eq!(rig.controller.stats(THREAD).images, 0);
    assert_eq!(picture(&rig, &grant, &got["frame"])["ok"], true, "a picture that was not given was not used");
}

#[test]
fn a_picture_that_was_asked_for_and_never_came_is_said_and_not_counted() {
    // A backend that sends no picture at all, as one that cannot make one: the look is given, and the agent is told that what it asked for is not given.
    let (rig, grant) = over(super::fake::Fake::new("Fixture"));
    let first = rig.look(THREAD, &grant);
    assert!(first["evidence"].get("image_dropped").is_none(), "a look that did not ask has nothing to say of a picture: {first}");
    let got = picture(&rig, &grant, &first["frame"]);
    assert_eq!(got["ok"], true, "the look itself is given: {got}");
    assert!(got["tree"].is_object() && got["evidence"].get("image").is_none(), "{got}");
    assert_eq!(got["evidence"]["image_dropped"], "no picture came", "it is never a yes that is silent about it: {got}");
    assert_eq!(rig.controller.stats(THREAD).images, 0);
    assert_eq!(picture(&rig, &grant, &got["frame"])["ok"], true, "a picture that was not given was not used");
}

#[test]
fn a_look_that_gives_neither_a_tree_nor_a_picture_is_a_refusal_for_a_window_and_for_a_screen() {
    // A backend that tells no tree: a screen that is looked at by its picture, which was not given. What is left is nothing, and nothing is not a yes.
    for scope in [Scope::Window, Scope::Display] {
        let rig = Rig::over(super::fake::Fake::new("Fixture").with_tree(Value::Null));
        rig.open(THREAD);
        let grant = rig.controller.grant(THREAD, "w1", scope, Authority::View, 60_000).expect("the person's yes is taken");
        let look = json!({ "v": 1, "op": "preview", "scope": scope.word(), "lease": grant.lease, "window": grant.window, "generation": grant.generation });
        let said = rig.ask(&Rig::agent(THREAD), look);
        assert_eq!((said["ok"].clone(), code(&said)), (json!(false), "failed"), "{scope:?}: {said}");
        assert!(said.get("tree").is_none() && said.get("evidence").is_none(), "{scope:?}: {said}");
        assert!(rig.told().iter().all(|event| !matches!(event, Event::Looked { .. })), "{scope:?}: no look was done");
        let counted = rig.controller.stats(THREAD);
        assert_eq!((counted.requests, counted.refused, counted.trees, counted.images), (1, 1, 0, 0), "{scope:?}");
    }
    // A look that has a tree to give is a look, with a picture asked for or not.
    let (rig, grant) = over(super::fake::Fake::new("Fixture"));
    assert_eq!(rig.look(THREAD, &grant)["ok"], true);
}

#[test]
fn looks_in_a_minute_are_limited_and_a_refused_look_does_not_reach_the_window() {
    let (rig, grant) = over(super::fake::Fake::new("Fixture"));
    for look in 1..=MOST_LOOKS_PER_MINUTE {
        assert_eq!(rig.look(THREAD, &grant)["ok"], true, "look {look}");
    }
    let previews = rig.fake.ops().iter().filter(|op| *op == "preview").count();
    let over = rig.look(THREAD, &grant);
    assert_eq!((over["ok"].clone(), code(&over)), (json!(false), "budget"), "{over}");
    assert_eq!(rig.fake.ops().iter().filter(|op| *op == "preview").count(), previews, "nothing was asked of the window");
    // Doing is not looking: the budget of looks does not hold back what the agent was told to do.
    let frame = json!("f1");
    assert_ne!(code(&rig.click(THREAD, &grant, &frame, "Save")), "budget");
    rig.wait(60_000);
    assert_eq!(rig.look(THREAD, &grant)["ok"], true, "a new minute has new looks");
}

#[test]
fn what_a_thread_asked_and_was_given_is_counted_and_ends_with_the_thread() {
    let rig = Rig::new();
    assert_eq!(rig.controller.stats(THREAD), Stats::default());
    let grant = rig.grant(THREAD, Authority::Do);
    let first = rig.look(THREAD, &grant);
    let done = rig.click(THREAD, &grant, &first["frame"], "Save");
    assert_eq!(done["ok"], true);
    let stale = rig.click(THREAD, &grant, &first["frame"], "Save");
    assert_eq!(code(&stale), "stale");
    let now = rig.controller.stats(THREAD);
    assert_eq!((now.requests, now.refused, now.trees, now.frames, now.images), (3, 1, 1, 2, 0), "{now:?}");
    assert_eq!(rig.controller.stats("thread-2"), Stats::default(), "another Thread has its own");
    rig.controller.thread_ended(THREAD);
    assert_eq!(rig.controller.stats(THREAD), Stats::default(), "the numbers end with the Thread");
}
