//! What a document of a plugin's list or section is taken as, and what it is refused for.

use serde_json::json;

use super::document::{self, Line, MOST_NODES, Node, parse};
use super::snapshot::Known;
use crate::plugin_proto::Tone;

fn known() -> Known {
    Known::of(&[("t1", &["p1", "p2"]), ("t2", &["p3"]), ("t3", &[]), ("t4", &[])])
}

fn never(_: &str, said: bool) -> bool {
    said
}

#[test]
fn a_document_of_groups_and_rows_is_taken_as_it_is_said() {
    let doc = parse(
        &json!({ "items": [
            { "group": "waiting", "title": "Waiting for you", "items": [
                { "thread": "t1", "pane": "p2", "title": "First", "note": "asks", "badge": 2, "tone": "warn" },
                { "thread": "t2" },
            ] },
            { "text": "That is all", "tone": "good" },
        ] }),
        &known(),
    )
    .expect("a document");
    let lines = doc.lines(&never);
    assert_eq!(lines.len(), 4);
    assert!(matches!(lines[0], Line::Group { id: "waiting", title: "Waiting for you", folded: false, count: 2, .. }));
    let Line::Thread { row, depth, stack } = lines[1] else { panic!("a row: {:?}", lines[1]) };
    assert_eq!((row.thread.as_str(), row.pane.as_deref(), row.badge.as_deref(), row.tone, depth, stack), ("t1", Some("p2"), Some("2"), Tone::Warn, 1, 0));
    assert!(matches!(lines[3], Line::Text { text: "That is all", tone: Tone::Good, depth: 0 }));
    assert_eq!(doc.left_out, 0);
}

#[test]
fn a_bare_list_is_a_document_and_nothing_is_one_with_no_lines() {
    assert_eq!(parse(&json!([{ "thread": "t1" }]), &known()).expect("a list").threads(), ["t1"]);
    for nothing in [json!(null), json!({}), json!([]), json!({ "items": [] })] {
        assert!(parse(&nothing, &known()).expect("empty").is_empty(), "{nothing}");
    }
    assert_eq!(parse(&json!({ "empty": "Nothing waits" }), &known()).expect("empty").empty.as_deref(), Some("Nothing waits"));
}

#[test]
fn a_thread_that_the_window_does_not_know_or_that_is_named_twice_is_left_out_and_not_refused() {
    let doc = parse(&json!([{ "thread": "t1" }, { "thread": "gone" }, { "thread": "t1" }, { "thread": "t2" }]), &known()).expect("a document");
    assert_eq!(doc.threads(), ["t1", "t2"]);
    assert_eq!(doc.left_out, 2, "the stale one and the second naming");
}

#[test]
fn a_group_that_has_nothing_left_is_not_drawn_and_a_stack_under_a_gone_thread_takes_its_place() {
    let doc = parse(
        &json!([
            { "group": "stale", "items": [{ "thread": "gone" }] },
            { "thread": "gone", "items": [{ "thread": "t3" }, { "thread": "t4" }] },
        ]),
        &known(),
    )
    .expect("a document");
    assert_eq!(doc.threads(), ["t3", "t4"]);
    assert!(doc.lines(&never).iter().all(|line| matches!(line, Line::Thread { stack: 0, .. })), "the stack is drawn where its parent stood");
}

#[test]
fn a_pane_the_thread_does_not_have_is_dropped_and_the_press_goes_to_the_thread() {
    let doc = parse(&json!([{ "thread": "t1", "pane": "p3" }, { "thread": "t2", "pane": "p3" }]), &known()).expect("a document");
    let stops = doc.stops(&never);
    assert_eq!((stops[0].pane.as_deref(), stops[1].pane.as_deref()), (None, Some("p3")), "p3 is a pane of t2 and not of t1");
}

#[test]
fn a_stack_stands_under_its_row_and_a_folded_group_hides_its_rows_from_the_keys() {
    let doc = parse(&json!([{ "group": "g", "folded": true, "items": [{ "thread": "t1", "items": [{ "thread": "t3" }] }] }, { "thread": "t2" }]), &known()).expect("a document");
    assert_eq!(doc.stops(&never).iter().map(|stop| stop.thread.as_str()).collect::<Vec<_>>(), ["t2"], "the rows of a folded group are no stops");
    let open = |_: &str, _: bool| false;
    let lines = doc.lines(&open);
    assert!(matches!(lines[2], Line::Thread { row, depth: 1, stack: 1 } if row.thread == "t3"), "{:?}", lines[2]);
    assert_eq!(doc.stops(&open).len(), 3);
    assert!(matches!(doc.lines(&never)[0], Line::Group { folded: true, count: 2, .. }), "a folded group still counts what it holds");
}

#[test]
fn a_document_that_is_not_made_as_the_guide_says_is_refused_with_words_that_say_where() {
    let refused = |value: serde_json::Value| parse(&value, &known()).expect_err("refused");
    assert!(refused(json!([{ "thread": "t1", "group": "g" }])).contains("line 1 of the answer must be a `group`, a `thread` or a `text`"));
    assert!(refused(json!([{ "title": "no kind" }])).contains("one of them"));
    assert!(refused(json!([{ "thread": "t1", "tone": "loud" }])).contains("one of neutral, accent, good, warn, bad, info"));
    assert!(refused(json!([{ "thread": 7 }])).contains("`thread` is the id of a Thread"));
    assert!(refused(json!([{ "thread": "t1", "title": 7 }])).contains("`title` is words"));
    assert!(refused(json!([{ "group": "g", "items": [] }, { "group": "g", "items": [] }])).contains("two groups are called `g`"));
    assert!(refused(json!([{ "group": "", "items": [] }])).contains("`group` is the id of the group"));
    assert!(refused(json!([{ "group": "g", "folded": "yes" }])).contains("`folded` is true or false"));
    assert!(refused(json!([{ "thread": "t1", "items": [{ "text": "no" }] }])).contains("only Threads stand in a stack"));
    assert!(refused(json!("words")).contains("not a table of lines"));
    assert!(refused(json!({ "items": 3 })).contains("`items` is not a list of lines"));
}

#[test]
fn a_document_that_is_too_big_or_too_deep_is_refused() {
    let many: Vec<_> = (0..=MOST_NODES).map(|_| json!({ "text": "x" })).collect();
    assert!(parse(&json!(many), &known()).expect_err("too many").contains("more than 600 lines"));
    let few: Vec<_> = (0..MOST_NODES).map(|_| json!({ "text": "x" })).collect();
    assert!(parse(&json!(few), &known()).is_ok(), "the most is allowed");
    let mut deep = json!({ "thread": "t1" });
    for level in 0..document::MOST_DEPTH {
        deep = json!({ "group": format!("g{level}"), "items": [deep] });
    }
    assert!(parse(&json!([deep]), &known()).expect_err("too deep").contains("levels down"));
}

#[test]
fn words_are_made_fit_for_a_line_and_cut() {
    let long = "w".repeat(500);
    let doc = parse(&json!([{ "thread": "t1", "title": format!("one\n\ttwo\u{1b}[31m{long}"), "badge": "a-very-long-badge-text" }]), &known()).expect("a document");
    let Node::Thread(row) = &doc.items[0] else { panic!("a row") };
    let title = row.title.as_deref().unwrap_or_default();
    assert!(title.starts_with("one two ") && !title.contains('\u{1b}') && title.chars().count() <= document::TITLE_LETTERS + 1, "{title:?}");
    assert!(row.badge.as_deref().is_some_and(|badge| badge.chars().count() <= document::BADGE_LETTERS + 1));
}

#[test]
fn narrowing_keeps_the_threads_that_are_wanted_and_lets_the_stack_of_a_left_out_one_take_its_place() {
    let doc = parse(
        &json!({ "items": [
            { "group": "a", "items": [{ "thread": "t1", "items": [{ "thread": "t3" }] }, { "thread": "t2" }] },
            { "group": "b", "items": [{ "thread": "t4" }, { "text": "Nothing else" }] },
            { "text": "End" },
        ] }),
        &known(),
    )
    .expect("a document");
    let narrowed = doc.narrowed(&|thread| thread != "t1" && thread != "t4", true);
    assert_eq!(narrowed.threads(), ["t3", "t2"], "the stack of t1 is drawn where t1 stood");
    let lines = narrowed.lines(&never);
    assert!(matches!(lines[0], Line::Group { id: "a", count: 2, .. }));
    assert!(lines.iter().any(|line| matches!(line, Line::Group { id: "b", .. })), "a group that still has a line of words is kept while the words are");
    assert!(matches!(lines.last(), Some(Line::Text { text: "End", .. })));

    let searching = doc.narrowed(&|thread| thread == "t2", false);
    assert_eq!(searching.threads(), ["t2"]);
    assert_eq!(searching.lines(&never).len(), 2, "one group and its row: a search says no words of the plugin's own");
}

#[test]
fn narrowing_to_nothing_leaves_a_document_that_draws_nothing_and_keeps_what_it_says_when_empty() {
    let doc = parse(&json!({ "items": [{ "group": "a", "items": [{ "thread": "t1" }] }], "empty": "Nothing waits" }), &known()).expect("a document");
    let narrowed = doc.narrowed(&|_| false, false);
    assert!(narrowed.is_empty() && narrowed.lines(&never).is_empty());
    assert_eq!(narrowed.empty.as_deref(), Some("Nothing waits"));
}
