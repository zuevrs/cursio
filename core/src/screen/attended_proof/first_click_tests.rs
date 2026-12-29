//! The first click: the fixture is a window that the boundary can look at and work, and it refuses what a window behind the boundary must refuse.

use super::bench::{Bench, by, value_of};
use super::fixture::{APP, Build, Input, Kind};
use crate::screen::attended::{Adapter, Authority};
use serde_json::{Value, json};

fn code(reply: &Value) -> &str {
    reply["code"].as_str().unwrap_or("")
}

#[test]
fn a_click_goes_round_the_boundary_and_the_window_answers_it() {
    let bench = Bench::new(Build::A);
    let grant = bench.grant("thread-1", Authority::Do);
    let seen = bench.look("thread-1", &grant);
    assert_eq!(seen["ok"], true, "{seen}");
    let typed = bench.work("thread-1", &grant, &seen["frame"], by("textfield", "Name", &[]), json!({ "kind": "type", "text": "Ada" }));
    assert_eq!(typed["ok"], true, "{typed}");
    let save = by("button", "Save", &[("toolbar", "Main")]);
    let clicked = bench.work("thread-1", &grant, &typed["frame"], save, json!("click"));
    assert_eq!(clicked["ok"], true, "{clicked}");
    assert_eq!(bench.fixture.clicks(), ["Save"]);
    assert_eq!(bench.fixture.typed(), "Ada");
    // Build A leaves the name out of the status line: the defect there is to find, and it is seen in the window and not told.
    let after = bench.look("thread-1", &grant);
    assert_eq!(value_of(&after["tree"], "Status").as_deref(), Some("Saved: "), "{after}");
    assert_eq!(value_of(&after["tree"], "Name").as_deref(), Some("Ada"), "{after}");
}

#[test]
fn the_tree_is_the_look_and_a_password_is_never_in_it() {
    let bench = Bench::new(Build::A);
    let grant = bench.grant("thread-1", Authority::View);
    bench.fixture.person_types("typed-by-hand");
    let seen = bench.look("thread-1", &grant);
    assert_eq!(seen["ok"], true, "{seen}");
    assert_eq!(value_of(&seen["tree"], "Name").as_deref(), Some("typed-by-hand"));
    let flat = seen.to_string();
    let password = seen["tree"]["children"].as_array().unwrap().iter().find(|node| node["name"] == "Password").expect("the Password field is in the tree");
    assert_eq!(password["secure"], true, "{password}");
    assert!(password.get("value").is_none(), "a password has no value to read: {password}");
    // A look is a tree and the window's facts, and no picture.
    assert!(seen["evidence"].get("picture").is_none() && !flat.contains("picture"), "{seen}");
    assert_eq!(seen["evidence"]["window"]["app"], APP);
}

#[test]
fn a_password_is_typed_by_hand_and_nothing_reaches_it() {
    let bench = Bench::new(Build::A);
    let grant = bench.grant("thread-1", Authority::Do);
    let seen = bench.look("thread-1", &grant);
    let reply = bench.work("thread-1", &grant, &seen["frame"], by("textfield", "Password", &[]), json!({ "kind": "type", "text": "hunter2" }));
    assert_eq!(code(&reply), "protected", "{reply}");
    assert!(bench.fixture.input().is_empty(), "no key reached the window");
}

#[test]
fn the_window_takes_no_word_from_anybody_but_the_controller() {
    let bench = Bench::new(Build::A);
    let grant = bench.grant("thread-1", Authority::Do);
    let seen = bench.look("thread-1", &grant);
    let direct = bench.fixture.handle(&json!({
        "v": 1, "op": "act", "window": grant.window, "generation": grant.generation, "frame": seen["frame"],
        "selector": by("button", "Save", &[("toolbar", "Main")]), "action": { "kind": "click" },
    }));
    assert_eq!(direct["ok"], false, "{direct}");
    assert!(bench.fixture.input().is_empty(), "a request that carries no host is not carried out");
}

#[test]
fn a_switched_off_button_is_not_pressed() {
    let bench = Bench::new(Build::B);
    let grant = bench.grant("thread-1", Authority::Do);
    let seen = bench.look("thread-1", &grant);
    let save = by("button", "Save changes", &[("group", "Actions")]);
    let reply = bench.work("thread-1", &grant, &seen["frame"], save, json!("click"));
    assert_eq!(code(&reply), "failed", "{reply}");
    assert!(bench.fixture.input().is_empty());
}

#[test]
fn the_model_has_the_elements_the_real_fixture_declares() {
    let declared: Value = serde_json::from_str(include_str!("../../../../tools/attended/fixture/builds.json")).expect("the manifest is JSON");
    assert_eq!(declared["app"], APP);
    for build in Build::BOTH {
        let one = &declared["builds"][build.word()];
        assert_eq!(one["bundle"], build.bundle());
        let elements = one["elements"].as_array().expect("a build lists its elements");
        let layout = build.layout();
        assert_eq!(elements.len(), layout.len(), "build {}", build.word());
        for (element, spec) in elements.iter().zip(layout) {
            let within: Vec<(String, String)> = element["within"]
                .as_array()
                .unwrap()
                .iter()
                .map(|pair| (pair[0].as_str().unwrap().to_string(), pair[1].as_str().unwrap().to_string()))
                .collect();
            let wanted: Vec<(String, String)> = spec.within.iter().map(|(role, name)| (role.to_string(), name.to_string())).collect();
            assert_eq!((element["role"].as_str(), element["name"].as_str()), (Some(spec.role), Some(spec.name)), "build {}", build.word());
            assert_eq!(within, wanted, "{} of build {}", spec.name, build.word());
            let kind = match spec.kind {
                Kind::Container => "container",
                Kind::Button => "button",
                Kind::Field => "field",
                Kind::Secret => "secret",
                Kind::Label => "label",
            };
            assert_eq!(element["kind"], kind, "{} of build {}", spec.name, build.word());
        }
    }
}

#[test]
fn what_reaches_the_window_is_written_down_in_order() {
    let bench = Bench::new(Build::A);
    let grant = bench.grant("thread-1", Authority::Do);
    let seen = bench.look("thread-1", &grant);
    let typed = bench.work("thread-1", &grant, &seen["frame"], by("textfield", "Name", &[]), json!({ "kind": "type", "text": "Al" }));
    let delete = by("button", "Delete", &[("toolbar", "Main")]);
    let clicked = bench.work("thread-1", &grant, &typed["frame"], delete, json!("click"));
    assert_eq!(clicked["ok"], true, "{clicked}");
    assert_eq!(
        bench.fixture.input(),
        [
            Input::Key { into: "Name".to_string(), ch: 'A' },
            Input::Key { into: "Name".to_string(), ch: 'l' },
            Input::Click("Delete".to_string()),
        ]
    );
    assert_eq!(bench.fixture.status(), "Deleted");
    assert_eq!(bench.fixture.name(), "");
}
