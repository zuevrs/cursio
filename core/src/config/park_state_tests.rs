//! The pile of parked panes in the saved layout (`t3`, `State::parked`): a layout from before parking has none, a card that cannot be read is
//! left out and costs the person no tab, and a pile that is not a list reads as empty.

use super::*;
use serde_json::{Value, json};

fn card(pane: u32) -> Value {
    json!({ "root": { "leaf": { "pane": pane, "cwd": "/tmp" } }, "focused": pane })
}

#[test]
fn a_layout_from_before_parking_has_no_pile() {
    for (commit, text) in restore_state_tests::HISTORY {
        let state = read_what_can_be_read(text).unwrap_or_else(|| panic!("{commit} is read"));
        assert!(state.parked.is_empty(), "{commit}");
    }
}

#[test]
fn a_card_that_cannot_be_read_is_left_out_and_the_others_and_the_tabs_stay() {
    let text = json!({ "version": 0, "tabs": [card(1)], "parked": [card(7), { "root": 5 }, card(9), "junk"] }).to_string();
    assert!(serde_json::from_str::<State>(&text).is_err(), "whole, the layout is not in words this build knows");
    let state = read_what_can_be_read(&text).expect("the rest is read");
    assert_eq!(state.tabs.len(), 1, "the person's tab is worth more than a card that is not understood");
    assert_eq!(state.parked.iter().map(|card| card.focused).collect::<Vec<_>>(), vec![7, 9]);
}

#[test]
fn a_pile_that_is_not_a_list_reads_as_empty_and_costs_no_tab() {
    let text = json!({ "tabs": [card(1)], "parked": "all of them" }).to_string();
    let state = read_what_can_be_read(&text).expect("the rest is read");
    assert_eq!(state.tabs.len(), 1);
    assert!(state.parked.is_empty());
}

#[test]
fn an_agents_record_in_a_card_that_this_build_cannot_read_is_dropped_and_the_card_stays() {
    let mut damaged = card(4);
    damaged["agents"] = json!({ "4": 5 });
    let text = json!({ "tabs": [card(1)], "parked": [damaged] }).to_string();
    let state = read_what_can_be_read(&text).expect("the rest is read");
    assert_eq!(state.parked.len(), 1);
    assert!(state.parked[0].agents.is_empty());
}
