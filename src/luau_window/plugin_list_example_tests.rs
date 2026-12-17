//! The two example plugins that ship with the lists and sections of plugins (`plugins/waiting-first`, `plugins/waiting-board`), run as the window runs them: the real `init.luau` in a real VM, asked
//! with the fixtures of their folders (invented Threads of invented projects) in the form that the window gives, and the answer read by the reader that the window uses. A guide that is followed
//! gives a plugin that works, and these are what a person who follows it starts from.

use std::time::Instant;

use serde_json::Value as Json;

use super::host::Host;
use super::world_tests::World;
use crate::plugin_host::{Budgets, board_sections, parse_manifest, sidebar_list};
use crate::plugin_list::document::{self, Doc, Node, Row};
use crate::plugin_list::snapshot::Known;
use crate::plugin_proto::Tone;

const FIRST_CODE: &str = include_str!("../../plugins/waiting-first/init.luau");
const FIRST_MANIFEST: &str = include_str!("../../plugins/waiting-first/plugin.toml");
const FIRST_THREADS: &str = include_str!("../../plugins/waiting-first/fixtures/threads.json");
const FIRST_QUIET: &str = include_str!("../../plugins/waiting-first/fixtures/quiet.json");
const FIRST_NONE: &str = include_str!("../../plugins/waiting-first/fixtures/none.json");
const BOARD_CODE: &str = include_str!("../../plugins/waiting-board/init.luau");
const BOARD_MANIFEST: &str = include_str!("../../plugins/waiting-board/plugin.toml");
const BOARD_THREADS: &str = include_str!("../../plugins/waiting-board/fixtures/threads.json");
const BOARD_QUIET: &str = include_str!("../../plugins/waiting-board/fixtures/quiet.json");

/// The ids that a plugin that was given `fixture` may name.
fn known_of(fixture: &Json) -> Known {
    let owned: Vec<(String, Vec<String>)> = fixture["threads"]
        .as_array()
        .expect("threads")
        .iter()
        .map(|thread| {
            let panes = thread["panes"].as_array().expect("panes").iter().map(|pane| pane["id"].as_str().expect("a pane id").to_string()).collect();
            (thread["id"].as_str().expect("a thread id").to_string(), panes)
        })
        .collect();
    let lent: Vec<(&str, Vec<&str>)> = owned.iter().map(|(thread, panes)| (thread.as_str(), panes.iter().map(String::as_str).collect())).collect();
    let slices: Vec<(&str, &[&str])> = lent.iter().map(|(thread, panes)| (*thread, panes.as_slice())).collect();
    Known::of(&slices)
}

/// What the function `function` of the code `code` answers with, as a document, when the window gives it `fixture`.
fn answered(name: &str, code: &str, function: &str, fixture: &str) -> Doc {
    let world = World::new(name);
    world.plugin("example", code);
    world.approve("example");
    let mut host = Host::new(Budgets::default());
    let now = Instant::now();
    host.sync(world.plan(&["example"]), now);
    let fixture: Json = serde_json::from_str(fixture).expect("a fixture is JSON");
    let (answer, _) = host.ask("example", function, fixture.clone(), now);
    let value = answer.unwrap_or_else(|told| panic!("the plugin answers: {told:?}"));
    document::parse(&value, &known_of(&fixture)).unwrap_or_else(|why| panic!("a document that the window takes: {why}\n{value}"))
}

fn group<'a>(nodes: &'a [Node], id: &str) -> (&'a str, &'a [Node]) {
    nodes
        .iter()
        .find_map(|node| match node {
            Node::Group { id: found, title, items, .. } if found == id => Some((title.as_str(), items.as_slice())),
            _ => None,
        })
        .unwrap_or_else(|| panic!("a group {id}: {nodes:?}"))
}

fn rows(nodes: &[Node]) -> Vec<&Row> {
    nodes
        .iter()
        .filter_map(|node| match node {
            Node::Thread(row) => Some(row),
            _ => None,
        })
        .collect()
}

#[test]
fn the_examples_manifests_register_their_own_surface_and_say_the_word_for_it() {
    let first = parse_manifest(FIRST_MANIFEST, "waiting-first").expect("the list example's manifest");
    assert!(sidebar_list::declares(&first) && !board_sections::declares(&first));
    assert_eq!(sidebar_list::offered(&first).len(), 1);
    assert!(sidebar_list::allows(&first, "waiting-first"));
    assert!(first.unknown.is_empty(), "{:?}", first.unknown);

    let board = parse_manifest(BOARD_MANIFEST, "waiting-board").expect("the Board example's manifest");
    assert!(board_sections::declares(&board) && !sidebar_list::declares(&board));
    assert_eq!(board_sections::offered(&board).len(), 1);
    assert!(board_sections::allows(&board, "waiting"));
    assert!(board.unknown.is_empty(), "{:?}", board.unknown);
}

#[test]
fn the_list_example_puts_the_threads_that_wait_first_in_a_group_for_each_project_the_longest_wait_on_top() {
    let doc = answered("example-first", FIRST_CODE, "sidebar_waiting_first", FIRST_THREADS);
    let (title, projects) = group(&doc.items, "waiting");
    assert_eq!(title, "Waiting for you");
    // The project whose Thread has waited longest is the first group, and a project's Threads are the longest wait first, the window's order where two waited alike.
    let docs: Vec<&str> = match &projects[0] {
        Node::Group { title, items, .. } => {
            assert_eq!(title, "docs");
            rows(items).iter().map(|row| row.thread.as_str()).collect()
        }
        other => panic!("a group of a project: {other:?}"),
    };
    assert_eq!(docs, ["t3"]);
    match &projects[1] {
        Node::Group { title, items, .. } => {
            assert_eq!(title, "parser");
            assert_eq!(rows(items).iter().map(|row| row.thread.as_str()).collect::<Vec<_>>(), ["t1", "t5"]);
        }
        other => panic!("a group of a project: {other:?}"),
    }
    // The rest follow under their own heading, in groups of their projects.
    let (title, rest) = group(&doc.items, "rest");
    assert_eq!(title, "The rest");
    assert_eq!(rest.len(), 2);
    assert_eq!(doc.threads(), ["t3", "t1", "t5", "t2", "t4"]);
    assert_eq!(doc.left_out, 0);
}

#[test]
fn a_press_on_a_waiting_row_of_the_list_example_lands_on_the_pane_that_asks() {
    let doc = answered("example-first-panes", FIRST_CODE, "sidebar_waiting_first", FIRST_THREADS);
    let stops = doc.stops(&|_, said| said);
    let pane_of = |thread: &str| stops.iter().find(|stop| stop.thread == thread).map(|stop| stop.pane.clone());
    // t3 has two panes and the second one asks: that is the one named. The ones that do not wait name none.
    assert_eq!(pane_of("t3"), Some(Some("p32".to_string())));
    assert_eq!(pane_of("t1"), Some(Some("p11".to_string())));
    assert_eq!(pane_of("t5"), Some(Some("p51".to_string())));
    assert_eq!(pane_of("t2"), Some(None));
    assert_eq!(pane_of("t4"), Some(None));
}

#[test]
fn the_list_example_says_that_nothing_waits_and_keeps_the_rest_of_the_threads() {
    let doc = answered("example-first-quiet", FIRST_CODE, "sidebar_waiting_first", FIRST_QUIET);
    assert!(matches!(&doc.items[0], Node::Text { text, tone: Tone::Good } if text == "Nothing waits for you"), "{:?}", doc.items[0]);
    let (_, rest) = group(&doc.items, "rest");
    assert_eq!(rest.len(), 2);
    assert_eq!(doc.threads(), ["t2", "t4"]);
}

#[test]
fn the_list_example_with_no_threads_gives_an_empty_word_and_no_rows() {
    let doc = answered("example-first-none", FIRST_CODE, "sidebar_waiting_first", FIRST_NONE);
    assert!(doc.threads().is_empty());
    assert_eq!(doc.empty.as_deref(), Some("No Threads yet"));
}

#[test]
fn the_board_example_lists_what_waits_the_longest_first_with_the_project_and_the_pane_that_asks() {
    let doc = answered("example-board", BOARD_CODE, "board_waiting", BOARD_THREADS);
    let listed = rows(&doc.items);
    let said: Vec<(&str, Option<&str>, Option<&str>, Option<&str>)> = listed.iter().map(|row| (row.thread.as_str(), row.pane.as_deref(), row.note.as_deref(), row.badge.as_deref())).collect();
    assert_eq!(
        said,
        [("t3", Some("p32"), Some("docs"), Some("2h")), ("t1", Some("p11"), Some("parser"), Some("42m")), ("t5", Some("p51"), Some("parser"), Some("42m"))]
    );
    assert!(listed.iter().all(|row| row.tone == Tone::Warn));
    // It names only Threads that wait: what works, what is done and what is idle are not in it.
    assert!(!doc.threads().contains(&"t2") && !doc.threads().contains(&"t4"));
}

#[test]
fn the_board_example_with_nothing_waiting_has_no_rows_and_its_own_word_for_it() {
    let doc = answered("example-board-quiet", BOARD_CODE, "board_waiting", BOARD_QUIET);
    assert!(doc.threads().is_empty());
    assert_eq!(doc.empty.as_deref(), Some("nothing waits"));
}
