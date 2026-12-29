//! A layout that names a pane that another pane took the place of while the layout was not written (`PaneInfo::replaced`): the pane that is there now is put in the place
//! of the old one, and no pane is put in two places (`mend::replaced_by`). No window and no server: the layout as it was saved, and what each pane that the server has says it
//! replaced.

use super::mend;
use super::*;
use std::collections::{BTreeMap, HashMap};

fn leaf(pane: u32) -> NodeState {
    NodeState::Leaf { pane, cwd: None }
}

fn columns(first: NodeState, second: NodeState) -> NodeState {
    NodeState::Split { axis: AxisState::Columns, ratio: 0.5, first: Box::new(first), second: Box::new(second) }
}

fn tab(root: NodeState, focused: u32) -> TabState {
    TabState { root, focused, name: None, kept_with: None, pinned: false, marks: BTreeMap::new(), zoomed: None, managers: Vec::new(), agents: BTreeMap::new(), floats: Vec::new(), panel: None }
}

/// The panes that the server has, each with the panes that it says it replaced.
fn held(panes: &[(u32, &[u32])]) -> HashMap<u32, Vec<u32>> {
    panes.iter().map(|(pane, replaced)| (*pane, replaced.to_vec())).collect()
}

#[test]
fn a_pane_that_took_the_place_of_a_named_one_is_put_there() {
    let saved = [tab(leaf(10), 10), tab(columns(leaf(11), leaf(12)), 11)];
    let tabs: Vec<&TabState> = saved.iter().collect();
    let put = mend::replaced_by(&tabs, &held(&[(10, &[]), (13, &[11]), (12, &[])]));
    assert_eq!(put, HashMap::from([(11, 13)]), "the shell that stood in 11 was replaced by 13");
}

#[test]
fn a_chain_of_replacements_is_followed_from_any_pane_of_it_that_the_layout_names() {
    // 3 was replaced by 4 and 4 by 5: the server holds 5, which says it replaced both.
    let live = held(&[(5, &[3, 4])]);
    let from_the_first = [tab(leaf(3), 3)];
    assert_eq!(mend::replaced_by(&from_the_first.iter().collect::<Vec<_>>(), &live), HashMap::from([(3, 5)]));
    let from_the_second = [tab(leaf(4), 4)];
    assert_eq!(mend::replaced_by(&from_the_second.iter().collect::<Vec<_>>(), &live), HashMap::from([(4, 5)]));
}

#[test]
fn a_new_pane_takes_one_place_only_so_that_no_pane_is_drawn_twice() {
    // A layout that names two panes of one chain: the first of them keeps the new pane.
    let saved = [tab(leaf(3), 3), tab(leaf(4), 4)];
    let put = mend::replaced_by(&saved.iter().collect::<Vec<_>>(), &held(&[(5, &[3, 4])]));
    assert_eq!(put, HashMap::from([(3, 5)]));
}

#[test]
fn a_pane_that_the_layout_names_itself_keeps_its_own_place() {
    // The layout names 11 and 13 both: 13 is in its place already, and 11 is simply gone.
    let saved = [tab(columns(leaf(11), leaf(13)), 11)];
    let put = mend::replaced_by(&saved.iter().collect::<Vec<_>>(), &held(&[(13, &[11])]));
    assert!(put.is_empty(), "{put:?}");
}

#[test]
fn a_pane_that_the_server_still_holds_is_not_taken_from_its_place() {
    // 6 says it replaced 2, but 2 is still there (it was not closed): the layout's 2 stays in 2.
    let saved = [tab(leaf(2), 2)];
    let put = mend::replaced_by(&saved.iter().collect::<Vec<_>>(), &held(&[(2, &[]), (6, &[2])]));
    assert!(put.is_empty(), "{put:?}");
}

#[test]
fn nothing_is_put_where_nothing_was_replaced() {
    let saved = [tab(columns(leaf(1), leaf(2)), 1)];
    assert!(mend::replaced_by(&saved.iter().collect::<Vec<_>>(), &held(&[(1, &[]), (3, &[])])).is_empty());
    assert!(mend::replaced_by(&[], &held(&[(3, &[1])])).is_empty());
}

#[test]
fn two_panes_that_say_they_took_one_place_do_not_leave_the_answer_to_the_order_of_a_map() {
    let saved = [tab(leaf(1), 1)];
    for _ in 0..8 {
        let put = mend::replaced_by(&saved.iter().collect::<Vec<_>>(), &held(&[(9, &[1]), (7, &[1]), (8, &[1])]));
        assert_eq!(put, HashMap::from([(1, 7)]));
    }
}

#[test]
fn a_float_or_a_card_of_the_pile_is_put_right_as_a_tile_is() {
    let mut floating = tab(leaf(20), 20);
    floating.floats.push(serde_json::from_str(r#"{"pane": 21}"#).expect("a float of one pane"));
    let pile = tab(leaf(22), 22);
    let put = mend::replaced_by(&[&floating, &pile], &held(&[(20, &[]), (31, &[21]), (32, &[22])]));
    assert_eq!(put, HashMap::from([(21, 31), (22, 32)]));
}
