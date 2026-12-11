//! The shells that a window held back and had not yet asked the server for are named in the layout by their panes (`State::unstarted`). The key is read as `muted` is: it stands or falls
//! with the tabs, a number in it that cannot be read costs that number, a key that is no list costs that key, and the tabs come back whatever it says.

use super::*;
use serde_json::{Value, json};

#[test]
fn a_number_of_the_unstarted_panes_that_is_no_pane_number_costs_that_number() {
    let layout = r#"{"server_id":7,"active":0,"tabs":[],"unstarted":[2,"x",-1,3.5,4]}"#;
    let state = read_what_can_be_read(layout).expect("a layout that is JSON is read");
    assert_eq!(state.unstarted, vec![2, 4], "the numbers that are pane numbers stay");
    assert_eq!(state.server_id, 7, "and what else the layout says");
}

#[test]
fn unstarted_panes_that_are_no_list_cost_that_word_and_nothing_else() {
    let layout = r#"{"server_id":7,"active":0,"tabs":[],"unstarted":"none"}"#;
    let state = read_what_can_be_read(layout).expect("a layout that is JSON is read");
    assert!(state.unstarted.is_empty());
    assert_eq!(state.server_id, 7);
}

#[test]
fn the_unstarted_panes_stand_or_fall_with_the_tabs_that_name_the_same_panes() {
    assert!(LAYOUT_KEYS.contains(&"unstarted"), "the numbers are of one run of the session server, as the tabs' are");
    // Another window of the same home wrote the file while this one changed its tabs: the tabs and the numbers that belong to them are this window's, together.
    let known: Value = json!({ "server_id": 1, "tabs": [], "unstarted": [3] });
    let ours: Value = json!({ "server_id": 1, "tabs": [{ "focused": 9 }], "unstarted": [3] });
    let file: Value = json!({ "server_id": 1, "tabs": [], "unstarted": [3, 5] });
    let merged = merged_layout(&known, &ours, &file).expect("three layouts are merged");
    assert_eq!(merged["unstarted"], json!([3]), "a key that stands with the tabs is not taken from a file that has other tabs");
    assert_eq!(merged["tabs"], ours["tabs"]);
}
