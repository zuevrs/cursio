//! The builders of `ui` as a plugin meets them: the nodes they make, the words and lists they take, and the mistakes they raise at the line that made them.

use serde_json::{Map, Value as Json, json};

use super::rig::plugin_limits;
use super::support::{plugin, start, start_with};
use super::ui::{FACES, kinds};
use super::{Failure, Limits, Spec, Vm};
use crate::tsp::KINDS;

/// The value that `body` returns, made in a VM that has `ui` and nothing of the program's besides.
fn built(name: &str, body: &str) -> Json {
    let vm = start(name, &format!("function build() {body} end"));
    vm.call("build", Json::Null).expect("the plugin builds")
}

/// The text of the error that `body` raises.
fn refused(name: &str, body: &str) -> String {
    let vm = start(name, &format!("function build() {body} end"));
    match vm.call("build", Json::Null) {
        Err(Failure::Script(why)) => why,
        other => panic!("{body}: {other:?}"),
    }
}

#[test]
fn a_builder_makes_a_node_of_its_kind_with_its_properties_its_children_and_its_id() {
    let node = built("node", r#"return ui.col{ id = "page", gap = 8, ui.text("Build"), ui.button{ id = "go", label = "Run" } }"#);
    assert_eq!(
        node,
        json!({
            "k": "col",
            "id": "page",
            "p": { "gap": 8 },
            "c": [{ "k": "text", "p": { "text": "Build" } }, { "k": "button", "id": "go", "p": { "label": "Run" } }]
        })
    );
}

#[test]
fn a_node_with_no_properties_and_no_children_is_its_kind_alone() {
    assert_eq!(built("bare", "return ui.spacer()"), json!({ "k": "spacer" }));
    assert_eq!(built("empty_table", "return ui.col{}"), json!({ "k": "col" }));
    assert_eq!(built("only_id", r#"return ui.rule{ id = "line" }"#), json!({ "k": "rule", "id": "line" }));
}

#[test]
fn a_string_stands_for_the_property_that_the_kind_shows_and_only_those_kinds_take_one() {
    for (kind, face) in FACES {
        let mut props = Map::new();
        props.insert(face.to_string(), json!("words"));
        let node = built(&format!("face_{kind}"), &format!(r#"return ui.{kind}("words")"#));
        assert_eq!(node, json!({ "k": kind, "p": props }), "{kind}");
    }
    for kind in kinds().filter(|kind| !FACES.iter().any(|(shown, _)| shown == kind)) {
        let why = refused(&format!("no_face_{kind}"), &format!(r#"return ui.{kind}("words")"#));
        assert!(why.contains(&format!("ui.{kind} takes a table of properties and children, not text")), "{kind}: {why}");
    }
}

#[test]
fn there_is_a_builder_for_each_kind_the_window_draws_from_a_document_and_for_nothing_else() {
    let vm = start("kinds", "function names() local out = {} for key in pairs(ui) do out[#out + 1] = key end table.sort(out) return out end");
    let mut expected: Vec<&str> = KINDS.to_vec();
    // Mended to the new fact: the kinds that only a plugin's document draws are a picture, bars or a line of numbers, and boxes with arrows.
    expected.extend(["image", "chart", "diagram"]);
    expected.sort_unstable();
    assert_eq!(vm.call("names", Json::Null), Ok(json!(expected)));
    for (kind, _) in FACES {
        assert!(expected.contains(kind), "a face for {kind}, which has no builder");
    }
}

#[test]
fn a_child_is_a_node_a_list_of_children_that_is_put_in_its_place_or_false_that_is_left_out() {
    let node = built(
        "children",
        r#"
        local rows = { ui.text("b"), ui.text("c") }
        local nested = { { ui.text("d") }, {} }
        local shown = false
        return ui.col{ ui.text("a"), rows, shown and ui.text("hidden"), nested, ui.text("e"), false }
        "#,
    );
    let words: Vec<&str> = node["c"].as_array().expect("children").iter().map(|child| child["p"]["text"].as_str().expect("words")).collect();
    assert_eq!(words, ["a", "b", "c", "d", "e"]);
}

#[test]
fn a_mistake_in_a_call_is_raised_at_the_line_of_the_plugin_that_made_it() {
    let vm = start("place", "function build()\n    local fine = ui.text(\"fine\")\n    return ui.col{ fine, \"loose words\" }\nend");
    match vm.call("build", Json::Null) {
        Err(Failure::Script(why)) => assert!(why.contains("main.luau:3: ui.col: child 2 is a string"), "{why}"),
        other => panic!("{other:?}"),
    }
}

#[test]
fn what_is_not_a_node_or_a_list_of_nodes_is_refused_and_the_words_say_which_child() {
    for (body, expected) in [
        ("return ui.col{ 5 }", "ui.col: child 1 is a number"),
        (r#"return ui.col{ ui.text("a"), true }"#, "ui.col: child 2 is true"),
        ("return ui.col{ print }", "ui.col: child 1 is a function"),
        ("return ui.col{ { name = 1 } }", "ui.col: child 1 is a table that is neither a node made by ui.* nor a list of children"),
        (r#"return ui.col{ { ui.text("a"), 7 } }"#, "ui.col: child 1.2 is a number"),
        (r#"return ui.col{ ui.text("a"), nil, ui.text("b") }"#, "ui.col: item 2 is missing"),
        (r#"return ui.col{ [1.5] = ui.text("a") }"#, "ui.col: a key that is not a position from 1 (1.5)"),
        (r#"return ui.col{ [0] = ui.text("a") }"#, "ui.col: a key that is not a position from 1 (0)"),
        ("return ui.col(7)", "ui.col takes a table, or text for a kind that shows words; it was given a number"),
        ("return ui.col(true)", "it was given true"),
        (r#"return ui.col"words""#, "ui.col takes a table of properties and children, not text"),
        ("return ui.text{ id = 5 }", "ui.text: id is a number, and an id is text"),
    ] {
        let why = refused("mistakes", body);
        assert!(why.contains(expected), "{body}: {why}");
    }
}

#[test]
fn a_plugin_cannot_change_the_builders_and_a_module_that_it_requires_has_them_too() {
    let folder = plugin(
        "module",
        &[
            ("main.luau", "local cards = require('lib/cards') function build() return cards.header('Hi') end function replace() ui.text = nil end function add() ui.mine = 1 end"),
            ("lib/cards.luau", "return { header = function(words) return ui.row{ ui.text(words) } end }"),
        ],
    );
    let vm = Vm::start(Spec::new("module", folder)).expect("the plugin starts");
    assert_eq!(vm.call("build", Json::Null), Ok(json!({ "k": "row", "c": [{ "k": "text", "p": { "text": "Hi" } }] })));
    for function in ["replace", "add"] {
        match vm.call(function, Json::Null) {
            Err(Failure::Script(why)) => assert!(why.contains("readonly"), "{function}: {why}"),
            other => panic!("{function}: {other:?}"),
        }
    }
}

#[test]
fn what_a_plugin_does_to_its_own_globals_does_not_reach_the_builders() {
    let node = built("own_globals", "type = nil error = nil next = nil pairs = nil ipairs = nil rawget = nil tostring = nil return ui.col{ ui.text('a') }");
    assert_eq!(node, json!({ "k": "col", "c": [{ "k": "text", "p": { "text": "a" } }] }));
}

#[test]
fn the_nodes_are_made_in_the_vm_so_that_its_memory_cap_holds_a_document_as_it_holds_anything_else() {
    let limits = Limits { memory: 4 << 20, ..plugin_limits() };
    let vm = start_with("flood", "function flood() local rows = {} for at = 1, 300000 do rows[at] = ui.text('x') end return ui.col(rows) end", limits, Vec::new()).expect("starts");
    assert_eq!(vm.call("flood", Json::Null), Err(Failure::Memory));
}
