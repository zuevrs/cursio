//! `list_sections`: the sections of the list at the side that the person made, as the layout file keeps them: the names in the order the person gave them, one key, none when there are none; the
//! marks of the tabs that say which section each is in; a layout written by hand with an entry that is no name or no mark costs that entry and not the list; and a save keeps the names that
//! the file has unless this process changed them (the names are the person's memory, and the marks are the layout).

use super::*;
use serde_json::json;

const REFERENCE: &str = include_str!("../../docs/REFERENCE.md");

fn layout() -> serde_json::Value {
    json!({ "server_id": 7, "active": 0, "tabs": [] })
}

#[test]
fn entries_of_the_names_and_of_the_marks_that_cannot_be_read_cost_those_entries_and_not_the_list() {
    let mut text = layout();
    text["list_sections"] = json!(["Review", 7, null, ["x"], "Later"]);
    text["list_tabs"] = json!([{ "panes": [1, 2], "section": "Review", "opened": 5 }, 3, { "panes": "x" }, { "panes": [4], "section": 9 }, { "panes": [6] }]);
    let state = read_what_can_be_read(&text.to_string()).expect("the layout reads");
    assert_eq!(state.list_sections, ["Review", "Later"], "the names that are words");
    assert_eq!(
        state.list_tabs,
        [ListTab { panes: vec![1, 2], section: Some("Review".into()), opened: Some(5) }, ListTab { panes: vec![6], section: None, opened: None }],
        "the marks that read"
    );
}

#[test]
fn a_layout_that_names_no_section_has_none_and_writes_no_key_for_them() {
    let state = read_what_can_be_read(&layout().to_string()).expect("the layout reads");
    assert!(state.list_sections.is_empty() && state.list_tabs.is_empty());
    let text = serde_json::to_string(&state).unwrap();
    assert!(!text.contains("list_sections") && !text.contains("list_tabs"), "{text}");
    let with = State { list_sections: vec!["Review".into()], ..state };
    assert!(serde_json::to_string(&with).unwrap().contains(r#""list_sections":["Review"]"#));
}

#[test]
fn the_names_are_the_persons_memory_and_the_marks_are_the_layout() {
    assert!(LAYOUT_KEYS.contains(&"list_tabs"), "the marks name tabs by the numbers of their panes, which are of one run of the server");
    assert!(!LAYOUT_KEYS.contains(&"list_sections"), "the names are not");
    let known = json!({ "server_id": 7, "active": 0, "tabs": [], "list_sections": ["A"] });
    let file = json!({ "server_id": 7, "active": 0, "tabs": [], "list_sections": ["A", "B"] });
    let merged = merged_layout(&known, &known, &file).expect("a layout");
    assert_eq!(merged["list_sections"], json!(["A", "B"]), "what this process did not change is what the file has now");
    let mut ours = known.clone();
    ours["list_sections"] = json!(["A", "C"]);
    let merged = merged_layout(&known, &ours, &file).expect("a layout");
    assert_eq!(merged["list_sections"], json!(["A", "C"]), "and what it changed is what it says");
}

#[test]
fn the_reference_says_how_a_section_is_made_named_moved_and_taken_away() {
    let row = REFERENCE.lines().find(|line| line.starts_with("| `list_sort` |")).expect("the table has a row for list_sort");
    for word in ["`New section\u{2026}`", "`Rename section`", "`Move section up`", "`Move section down`", "`Delete section`", "two presses", "layout file"] {
        assert!(row.contains(word), "the row of list_sort in REFERENCE.md does not say {word}");
    }
}
