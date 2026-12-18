//! The chevron on a Manager's row folds its helpers, so it is there only where a press changes the list (his A1182: an arrow that turns and moves nothing is no arrow). Mended to the new
//! fact (a person can fold the whole tree from its chevron): a fold that the person presses puts away the whole line of helpers but the tab in front, the ones that finished unseen and the one
//! that asks too, so a Manager whose only helper finished and has not been looked at has its chevron, and a question never opens a line that was folded; the row keeps its count and how many
//! ask. A window of GPUI's test platform with stand-in panes; the model of what a fold keeps is `sidebar/nest_tests.rs`, and the press that folds a crowd is `tab_list_nest_tests.rs`.

use super::popover_kit::{click, spots};
use super::tab_list_rows_tests::{agent, middle_of, open, point_at, set, Opened};
use super::*;
use crate::wire::AgentState;
use gpui_kit::{AnyWindowHandle, TestAppContext};

// Numbers that no other test gives a pane.
const MANAGER: PaneId = 44201;
const WEATHER: PaneId = 44202;

/// A Manager in front and one helper that it began, which does what `state` says.
fn a_manager_with_one_helper(cx: &mut TestAppContext, state: AgentState) -> Opened {
    let opened = open(cx, &[(MANAGER, "claude"), (WEATHER, "weather")], false);
    let view = opened.2.clone();
    cx.update(|cx| view.read(cx).session.set_parent_pane(WEATHER, MANAGER));
    set(cx, &view, MANAGER, agent(AgentState::Working, Some("Leading the release")));
    set(cx, &view, WEATHER, agent(state, None));
    opened
}

/// The tabs that a frame draws a row for, top to bottom.
fn listed(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Vec<usize> {
    let mut rows: Vec<(usize, f32)> =
        spots(cx, handle, "side-tab-").into_iter().filter_map(|(name, at)| Some((name.strip_prefix("side-tab-")?.parse().ok()?, at[1]))).collect();
    rows.sort_by(|a, b| a.1.total_cmp(&b.1));
    rows.into_iter().map(|(place, _)| place).collect()
}

/// The rows that have a chevron in a frame drawn now.
fn chevrons(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Vec<String> {
    spots(cx, handle, "side-nest-").into_keys().filter_map(|name| name.strip_prefix("side-nest-chevron-").map(str::to_string)).collect()
}

#[gpui_kit::test]
fn a_manager_whose_only_helper_finished_unseen_has_a_chevron_that_folds_the_whole_line_and_brings_it_back(cx: &mut TestAppContext) {
    let (_guard, handle, _view, _clock) = a_manager_with_one_helper(cx, AgentState::Done);
    assert_eq!(listed(cx, handle), [0, 1], "the helper that finished and was not looked at is news: a fold that nobody pressed keeps it, so it is listed");
    let (x, y) = middle_of(cx, handle, "side-tab-0");
    point_at(cx, handle, x, y);
    assert_eq!(chevrons(cx, handle), ["0"], "a press puts the helper away, so the row has its chevron");
    assert!(spots(cx, handle, "side-").contains_key("side-close-0"), "and the close beside it");
    click(cx, handle, "side-nest-", "side-nest-chevron-0");
    assert_eq!(listed(cx, handle), [0], "the person's fold puts away the helper that waits for a look as well");
    point_at(cx, handle, x, y);
    assert_eq!(chevrons(cx, handle), ["0"], "and the chevron stays to bring it back");
    point_at(cx, handle, 900.0, 600.0);
    assert_eq!(spots(cx, handle, "side-nest-").keys().filter(|name| name.starts_with("side-nest-count-")).count(), 1, "the count of helpers is the row's own, with or without the pointer");
    point_at(cx, handle, x, y);
    click(cx, handle, "side-nest-", "side-nest-chevron-0");
    assert_eq!(listed(cx, handle), [0, 1], "a second press lists it again");
}

#[gpui_kit::test]
fn the_chevron_is_there_while_a_helper_is_listed_or_away_and_a_helper_that_finishes_takes_nothing_from_it(cx: &mut TestAppContext) {
    let (_guard, handle, view, _clock) = a_manager_with_one_helper(cx, AgentState::Working);
    let (x, y) = middle_of(cx, handle, "side-tab-0");
    point_at(cx, handle, x, y);
    assert_eq!(chevrons(cx, handle), ["0"], "a helper at work is put away by a fold, so the Manager's row has its chevron");
    click(cx, handle, "side-nest-", "side-nest-chevron-0");
    assert_eq!(listed(cx, handle), [0], "the press put the helper away");
    point_at(cx, handle, x, y);
    assert_eq!(chevrons(cx, handle), ["0"], "and the chevron stays to bring it back");
    click(cx, handle, "side-nest-", "side-nest-chevron-0");
    assert_eq!(listed(cx, handle), [0, 1], "a second press lists it again");
    // It finishes while the person is away: it waits for a look and stays listed, and the arrow stays to fold it.
    set(cx, &view, WEATHER, agent(AgentState::Done, None));
    point_at(cx, handle, x, y);
    assert_eq!(chevrons(cx, handle), ["0"], "a helper that waits for a look can be folded away like any other");
    assert_eq!(listed(cx, handle), [0, 1]);
}

#[gpui_kit::test]
fn a_question_of_a_helper_does_not_open_a_line_that_the_person_folded_and_the_row_says_how_many_ask(cx: &mut TestAppContext) {
    let (_guard, handle, view, _clock) = a_manager_with_one_helper(cx, AgentState::Working);
    let (x, y) = middle_of(cx, handle, "side-tab-0");
    point_at(cx, handle, x, y);
    click(cx, handle, "side-nest-", "side-nest-chevron-0");
    assert_eq!(listed(cx, handle), [0], "the person folded the line");
    // The helper asks, and finishes after it: neither lists it again, and the Manager's row says that one asks while it does.
    set(cx, &view, WEATHER, agent(AgentState::Waiting, Some("Run the tests?")));
    point_at(cx, handle, 900.0, 600.0);
    assert_eq!(listed(cx, handle), [0], "a helper that asks does not open the line by itself");
    assert!(spots(cx, handle, "side-nest-").contains_key("side-nest-asking-0"), "the row says that one asks: {:?}", spots(cx, handle, "side-nest-").keys());
    set(cx, &view, WEATHER, agent(AgentState::Done, None));
    point_at(cx, handle, 900.0, 600.0);
    assert_eq!(listed(cx, handle), [0], "nor does one that finishes");
    assert!(!spots(cx, handle, "side-nest-").contains_key("side-nest-asking-0"), "and nothing is asked any more");
}
