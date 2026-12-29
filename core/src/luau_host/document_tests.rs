//! A plugin's document at the door of the host: the ids it is given, the duplicates it is refused for, and the budget at its exact edge, which is the edge of the function
//! that takes a panel's document (`tsp::panel::news`) and is read from it, never copied from a comment.

use serde_json::{Value as Json, json};

use super::document::finish;
use crate::plugin_proto::{ERR_BAD_PARAMS, ERR_CAP_REACHED};
use crate::tsp::MAX_DEPTH;
use crate::tsp::panel::{self, PANEL_NODES, PANEL_TEXT};

fn column(children: Vec<Json>) -> Json {
    json!({ "k": "col", "c": children })
}

fn text(words: &str) -> Json {
    json!({ "k": "text", "p": { "text": words } })
}

/// The same tree as `rows(n)` with a name on every node, which is the form that `news` takes as it is.
fn named_rows(count: usize) -> Json {
    column((0..count).map(|at| json!({ "id": format!("r{at}"), "k": "text", "p": { "text": "x" } })).collect())
}

fn rows(count: usize) -> Json {
    column((0..count).map(|_| text("x")).collect())
}

/// `levels` nodes one inside the other, the innermost a text.
fn chain(levels: usize) -> Json {
    let mut node = text("leaf");
    for _ in 1..levels {
        node = column(vec![node]);
    }
    node
}

/// The largest number of rows under a root that `news` takes, found by asking it, so that the edge below is the host's and not this file's belief of it.
fn most_rows_the_host_takes() -> usize {
    let (mut fits, mut over) = (0, PANEL_NODES + 1);
    while over - fits > 1 {
        let middle = (fits + over) / 2;
        if panel::news(&named_rows(middle)).is_ok() {
            fits = middle;
        } else {
            over = middle;
        }
    }
    fits
}

#[test]
fn a_node_with_no_id_is_given_its_place_and_one_that_names_itself_keeps_its_name() {
    let done = finish(column(vec![
        text("a"),
        json!({ "id": "save", "k": "button", "p": { "label": "Save" } }),
        column(vec![text("deep"), text("deeper")]),
        json!({ "id": "box", "k": "col", "c": [text("inside")] }),
    ]))
    .expect("taken");
    assert_eq!(done["c"][0]["id"], "main.1");
    assert_eq!(done["c"][1]["id"], "save");
    assert_eq!(done["c"][2]["id"], "main.3");
    assert_eq!(done["c"][2]["c"][1]["id"], "main.3.2");
    assert_eq!(done["c"][3]["c"][0]["id"], "box.1", "what is under a named node is counted from its name");
}

#[test]
fn what_comes_out_is_a_document_the_host_takes_and_finishing_it_again_changes_nothing() {
    let done = finish(column(vec![text("a"), column(vec![text("b")])])).expect("taken");
    assert!(panel::news(&done).is_ok());
    assert_eq!(finish(done.clone()), Ok(done));
}

#[test]
fn two_nodes_with_one_id_are_refused_and_the_words_name_both_places() {
    let twice = column(vec![json!({ "id": "x", "k": "text" }), column(vec![json!({ "id": "x", "k": "text" })])]);
    let told = finish(twice).expect_err("two nodes named x");
    assert_eq!(told.code, ERR_BAD_PARAMS);
    assert!(told.words.contains("two nodes have the id `x`: child 1 and child 2.1"), "{told}");
}

#[test]
fn an_id_that_a_made_one_would_get_is_refused_as_a_duplicate_in_either_order() {
    let named_after = column(vec![text("a"), json!({ "id": "main.1", "k": "text" })]);
    let told = finish(named_after).expect_err("main.1 is the first child's");
    assert!(told.words.contains("two nodes have the id `main.1`: child 1 and child 2"), "{told}");
    let named_before = column(vec![json!({ "id": "main.2", "k": "text" }), text("b")]);
    let told = finish(named_before).expect_err("main.2 is the second child's");
    assert!(told.words.contains("two nodes have the id `main.2`: child 1 and child 2"), "{told}");
}

#[test]
fn the_name_of_the_root_and_of_the_surface_are_taken() {
    for (document, name) in [
        (column(vec![json!({ "id": "main", "k": "text" })]), "main"),
        (column(vec![json!({ "id": "panel", "k": "text" })]), "panel"),
        (json!({ "id": "board", "k": "col", "c": [{ "id": "board", "k": "text" }] }), "board"),
    ] {
        let told = finish(document).expect_err(name);
        assert!(told.words.contains(&format!("two nodes have the id `{name}`")), "{name}: {told}");
    }
    // The surface may be given a name of its own, and the generated ids still start from the root.
    let done = finish(json!({ "id": "board", "k": "col", "c": [text("a")] })).expect("taken");
    assert_eq!((done["id"].as_str(), done["c"][0]["id"].as_str()), (Some("board"), Some("main.1")));
}

#[test]
fn what_is_not_a_node_is_refused_in_words_that_say_where() {
    let long = "x".repeat(65);
    for (document, expected) in [
        (json!("text"), "a document is a node made with ui.*"),
        (json!([1, 2]), "a document is a node made with ui.*"),
        (json!({}), "the root has no kind"),
        (json!({ "k": "" }), "the root has no kind"),
        (json!({ "k": "col", "c": "x" }), "the children of the root are a list"),
        (json!({ "k": "col", "c": [1] }), "child 1 is not a node"),
        (json!({ "k": "col", "c": [{ "k": "text" }, { "k": "col", "c": [{}] }] }), "child 2.1 has no kind"),
        (json!({ "k": "col", "p": [1, 2] }), "the properties of the root are named entries"),
        (json!({ "k": "col", "c": [{ "id": 5, "k": "text" }] }), "the id of child 1 is text of 1 to 64 bytes"),
        (json!({ "k": "col", "c": [{ "id": long, "k": "text" }] }), "the id of child 1 is text of 1 to 64 bytes"),
        (json!({ "k": "col", "c": [{ "id": "", "k": "text" }] }), "the id of child 1 is text of 1 to 64 bytes"),
    ] {
        let told = finish(document.clone()).expect_err(&document.to_string());
        assert_eq!(told.code, ERR_BAD_PARAMS, "{document}");
        assert!(told.words.contains(expected), "{document}: {told}");
    }
}

#[test]
fn a_table_with_nothing_in_it_is_no_properties_and_no_children() {
    // An empty table crosses from the VM as an empty list.
    let done = finish(json!({ "k": "col", "p": [], "c": [{ "k": "spacer", "p": [], "c": [] }] })).expect("taken");
    assert!(done.get("p").is_none() && done["c"][0].get("p").is_none());
}

#[test]
fn a_document_that_has_ops_is_the_protocols_own_form_and_is_left_to_the_host() {
    let ops = json!({ "ops": [["add", "main", "panel", null, { "id": "main", "k": "col" }]] });
    assert_eq!(finish(ops.clone()), Ok(ops));
    let told = finish(json!({ "ops": ["add"] })).expect_err("not an operation");
    assert_eq!(told.code, ERR_BAD_PARAMS);
}

#[test]
fn the_node_budget_is_the_hosts_and_the_edge_is_where_it_says() {
    let most = most_rows_the_host_takes();
    assert_eq!(most, PANEL_NODES - 2, "the surface, the root and the rows are the budget");
    assert!(finish(rows(most)).is_ok(), "{most} rows are taken");
    let told = finish(rows(most + 1)).expect_err("one row more");
    assert_eq!(told.code, ERR_CAP_REACHED);
    assert!(told.words.contains(&PANEL_NODES.to_string()), "{told}");
    // The host's words, not a second set of this file's.
    let hosts = panel::news(&named_rows(most + 1)).expect_err("the host refuses it too");
    assert_eq!(told.words, hosts.message());
}

#[test]
fn the_text_budget_is_the_hosts_and_the_edge_is_where_it_says() {
    let words = |bytes: usize| json!({ "k": "md", "p": { "text": "x".repeat(bytes) } });
    assert!(finish(words(PANEL_TEXT)).is_ok(), "a mebibyte of words is taken");
    let told = finish(words(PANEL_TEXT + 1)).expect_err("one byte more");
    assert_eq!(told.code, ERR_CAP_REACHED);
    assert!(told.words.contains("KiB"), "{told}");
    // Words in a property that is not a string of its own count as well: the host counts every string in the properties.
    let spans = json!({ "k": "md", "p": { "text": [{ "t": "x".repeat(PANEL_TEXT / 2 + 1) }, { "t": "x".repeat(PANEL_TEXT / 2) }] } });
    assert_eq!(finish(spans).expect_err("spans over the budget").code, ERR_CAP_REACHED);
}

#[test]
fn the_depth_limit_is_the_hosts_and_a_tree_deeper_than_any_is_refused_without_a_deep_walk() {
    assert!(finish(chain(MAX_DEPTH)).is_ok(), "a tree {MAX_DEPTH} levels deep is taken");
    let told = finish(chain(MAX_DEPTH + 1)).expect_err("one level more");
    assert_eq!(told.code, ERR_BAD_PARAMS);
    assert!(told.words.contains(&format!("deeper than {MAX_DEPTH} levels")), "{told}");
    // A tree of a thousand levels is stopped near the limit and not walked to its end.
    let told = finish(chain(1000)).expect_err("a thousand levels");
    assert!(told.words.contains(&format!("deeper than {MAX_DEPTH} levels")), "{told}");
}
