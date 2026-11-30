//! The Board in front of a window whose heads are the row (b4485, `pack_head_and_bar_leftovers_1130`, row 4: a window in one row, and the one with the list at the left, where the bar's buttons stand over the
//! heads): the head row stays above it, so the Board had a line of its own under the row and a cross at the end of that line, a few points off the pane's own cross in the head above it, which is two rows
//! and two crosses. Now the Board's cross is the cross of the head at the window's right end, in the place of the pane's own, and the Board's line has none; a window that has a row of its own for the bar
//! keeps the cross in the Board's line. The windows are GPUI's test platform.

use super::opens_from_tests::{FIRST, box_of, one_row};
use super::popover_kit::{click, spots};
use super::tab_menu_card_tests::render_frame;
use super::*;
use crate::config::{PaneHeadShows, PaneSurface, StripAt, TabsLayout};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::collections::BTreeMap;

fn board(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, open: bool) {
    cx.update_window(handle, |_, window, cx| {
        workspace.update(cx, |ws, cx| if open { ws.open_overview(window, cx) } else { ws.close_overview(window, cx) });
    })
    .expect("the window is open");
    render_frame(handle, cx);
}

fn is_open(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> bool {
    cx.update(|cx| workspace.read(cx).overview.is_some())
}

/// The window as it opens: two panes in a tab and the list of the tabs at the left, so no row of the bar is over the cards and the bar's buttons stand over the head of the card at the window's right edge.
fn default_window(cx: &mut TestAppContext) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    let (guard, handle, workspace) = super::popover_kit::window(cx, |window, cx| {
        let mut ws = super::door_tests::quiet_workspace(window, cx);
        ws.config.tabs = TabsLayout::Vertical;
        super::door_tests::tab_of(&mut ws, &[FIRST, FIRST + 1], "front", window, cx);
        super::door_tests::tab_of(&mut ws, &[FIRST + 2], "other", window, cx);
        ws.active = 0;
        ws
    });
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(1000.0), gpui_kit::px(1500.0)));
        window.bounds_changed(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    render_frame(handle, cx);
    (guard, handle, workspace)
}

#[gpui_kit::test]
fn with_the_board_in_front_the_head_at_the_right_end_has_its_cross_and_the_boards_line_has_none(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = one_row(cx);
    let last = FIRST + 1;
    let own = box_of(cx, handle, &format!("pane-close-{last}"));
    board(cx, handle, &workspace, true);
    assert!(is_open(cx, &workspace), "the Board is in front");
    let seen = spots(cx, handle, "");
    let close = *seen.get("overview-close").unwrap_or_else(|| panic!("the Board has a way out: {:?}", seen.keys().collect::<Vec<_>>()));
    let head = seen[&format!("pane-head-{last}")];
    assert!(close[1] >= head[1] && close[1] + close[3] <= head[1] + head[3], "the Board's cross is in the head's row, not in a line under it: {close:?} {head:?}");
    assert_eq!(close, own, "it stands in the place where the pane's own cross stood: one x, in one column");
    assert!(!seen.contains_key(&format!("pane-close-{last}")), "the pane's own cross is not drawn in the same place under it: the head has one cross");
    assert!(seen.contains_key(&format!("pane-close-{FIRST}")), "the head that is not at the right end keeps its own cross");
    // The Board's line holds its button and its words and no second cross: nothing of the Board's own stands at the right end of that line.
    let line = seen["overview-new-task"];
    assert!(line[1] > head[1] + head[3], "the Board's line is under the head's row: {line:?} {head:?}");
    let hint = seen["overview-hint"];
    assert!(hint[0] + hint[2] >= close[0] - 1.0, "the line of the Board runs on to the cross's column, with nothing at its end: {hint:?} {close:?}");
    // A press on it puts the Board away, and the pane's cross is back.
    click(cx, handle, "overview-", "overview-close");
    assert!(!is_open(cx, &workspace), "a press on the cross puts the Board away");
    let seen = spots(cx, handle, "");
    assert!(seen.contains_key(&format!("pane-close-{last}")) && !seen.contains_key("overview-close"), "the pane's cross is back and the Board's is gone");
}

#[gpui_kit::test]
fn in_a_window_with_the_list_at_the_left_the_head_at_the_right_edge_has_the_boards_cross_too(cx: &mut TestAppContext) {
    // The bar's buttons stand over the head of the card at the window's right edge and every head is in its card (`HeadRow::over`): the row above the Board is the heads' row there as in one row, so the
    // pane's cross that stood in it beside the Board's own, a column and a row off, is the Board's now.
    let (_guard, handle, workspace) = default_window(cx);
    let last = FIRST + 1;
    board(cx, handle, &workspace, true);
    assert!(is_open(cx, &workspace), "the Board is in front");
    let seen = spots(cx, handle, "");
    let close = *seen.get("overview-close").unwrap_or_else(|| panic!("the Board has a way out: {:?}", seen.keys().collect::<Vec<_>>()));
    let (head, more) = (seen[&format!("pane-head-{last}")], seen[&format!("pane-move-{last}")]);
    assert!(close[1] >= head[1] && close[1] + close[3] <= head[1] + head[3], "the Board's cross is in the head's row, not in a line under it: {close:?} {head:?}");
    assert!(close[0] >= more[0] + more[2] && close[0] + close[2] <= head[0] + head[2], "it is the last button of the head, after the `...`, where the pane's own cross stands: {close:?} {more:?} {head:?}");
    assert!(!seen.contains_key(&format!("pane-close-{last}")), "the head has one cross");
    assert!(seen.contains_key(&format!("pane-close-{FIRST}")), "the head that is not at the right edge keeps its own");
    let (line, hint) = (seen["overview-new-task"], seen["overview-hint"]);
    assert!(line[1] > head[1] + head[3], "the Board's line is under the head's row: {line:?} {head:?}");
    assert!(hint[0] + hint[2] >= close[0], "the line runs on to the cross's column with nothing at its end: {hint:?} {close:?}");
    click(cx, handle, "overview-", "overview-close");
    assert!(!is_open(cx, &workspace), "a press on the cross puts the Board away");
    let seen = spots(cx, handle, "");
    assert!(seen.contains_key(&format!("pane-close-{last}")) && !seen.contains_key("overview-close"), "the pane's cross is back and the Board's is gone");
}

#[gpui_kit::test]
fn a_window_with_a_row_for_the_bar_at_the_top_keeps_the_boards_cross_at_the_end_of_its_own_line_and_one_with_the_bar_at_the_foot_has_it_in_the_head(cx: &mut TestAppContext) {
    for at in [StripAt::Top, StripAt::Bottom] {
        let (_guard, handle, workspace) = super::popover_kit::window(cx, |window, cx| {
            let mut ws = super::door_tests::quiet_workspace(window, cx);
            ws.config.tabs = TabsLayout::Horizontal;
            ws.config.strip_at = at;
            super::door_tests::tab_of(&mut ws, &[FIRST + 10], "front", window, cx);
            super::door_tests::tab_of(&mut ws, &[FIRST + 11], "other", window, cx);
            ws
        });
        render_frame(handle, cx);
        board(cx, handle, &workspace, true);
        let seen = spots(cx, handle, "");
        let (close, new_task) = (seen.get("overview-close").copied(), seen.get("overview-new-task").copied());
        let (Some(close), Some(new_task)) = (close, new_task) else { panic!("{at:?}: the Board has its line and its cross: {:?}", seen.keys().collect::<Vec<_>>()) };
        let middle = |rect: [f32; 4]| rect[1] + rect[3] / 2.0;
        match at {
            // The bar's row is over the Board and the Board's line is under it: the cross is on the line of the Board's button, at its end.
            StripAt::Top => assert!((middle(close) - middle(new_task)).abs() <= 1.5, "{at:?}: the cross is on the line of the Board's button: {close:?} {new_task:?}"),
            // The bar is at the foot, so the top is the row of the heads, as in a window in one row: the cross is the head's.
            StripAt::Bottom => {
                let head = seen[&format!("pane-head-{}", FIRST + 10)];
                assert!(close[1] >= head[1] && close[1] + close[3] <= head[1] + head[3], "{at:?}: the cross is in the head's row: {close:?} {head:?}");
                assert!(!seen.contains_key(&format!("pane-close-{}", FIRST + 10)), "{at:?}: and the head has one cross");
            }
        }
    }
}

#[gpui_kit::test]
fn while_the_files_card_is_open_the_boards_line_keeps_its_own_cross(cx: &mut TestAppContext) {
    // The card of Files and Changes has a head at the window's right end with a cross of its own: the Board does not take a second place in the row.
    let (_guard, handle, workspace) = one_row(cx);
    cx.update(|cx| workspace.update(cx, |ws, _| ws.files.open = true));
    render_frame(handle, cx);
    board(cx, handle, &workspace, true);
    let seen = spots(cx, handle, "");
    let close = *seen.get("overview-close").expect("the Board has a way out");
    let head = seen[&format!("pane-head-{}", FIRST + 1)];
    assert!(close[1] > head[1] + head[3], "the Board's cross stays in its own line, under the row of the heads: {close:?} {head:?}");
    assert!(seen.contains_key(&format!("pane-close-{}", FIRST + 1)), "and the head keeps its own cross");
}

#[gpui_kit::test]
fn where_pane_head_is_hidden_the_boards_line_keeps_its_cross_for_a_head_that_is_not_drawn_has_none(cx: &mut TestAppContext) {
    // With `pane_head` hidden a head that asks nothing is not drawn at all, so a cross in it would be no way out: the Board keeps the one at the end of its line, under the row.
    let (_guard, handle, workspace) = one_row(cx);
    cx.update(|cx| workspace.update(cx, |ws, _| ws.config.pane_head = PaneHeadShows::Hidden));
    render_frame(handle, cx);
    board(cx, handle, &workspace, true);
    let seen = spots(cx, handle, "");
    let close = *seen.get("overview-close").expect("the Board has a way out");
    let head = seen[&format!("pane-head-{}", FIRST + 1)];
    assert!(close[1] > head[1] + head[3], "the Board's cross is in its own line, under the row of heads that are not drawn: {close:?} {head:?}");
    assert!(!cx.update(|cx| workspace.read(cx).board_close_in_the_row()), "and the window does not count the row as the place of the Board's close");
}

/// The look of the panes is a flag of the thread that draws: it goes back to cards when the test ends.
struct Cards;

impl Drop for Cards {
    fn drop(&mut self) {
        crate::design::sheet::set_surface(PaneSurface::Cards);
    }
}

#[gpui_kit::test]
fn the_lines_that_lie_over_the_panes_are_not_drawn_while_the_board_is_in_front_and_come_back_with_the_panes(cx: &mut TestAppContext) {
    // The Board lies under the heads, and the row above it is uncovered: a line round the focused pane, the line on a seam of the sheet and the one round the whole of it were drawn over the
    // panes and so stood in that row, alone, over the Board's ground. Nothing of the panes is in front while the Board is, so none of them is drawn.
    let _cards = Cards;
    let (_guard, handle, workspace) = one_row(cx);
    cx.update_window(handle, |_, _, cx| {
        workspace.update(cx, |ws, cx| {
            let mut config = ws.config.clone();
            config.pane_surface = PaneSurface::Sheet;
            ws.apply_config(&config, cx);
        });
    })
    .expect("the window is open");
    render_frame(handle, cx);
    let lines = |seen: &BTreeMap<String, [f32; 4]>| -> Vec<String> {
        seen.keys().filter(|name| name.starts_with("sheet-divider") || name.starts_with("sheet-line") || name.starts_with("pane-focus-line") || name.as_str() == "sheet-ring").cloned().collect()
    };
    let before = lines(&spots(cx, handle, ""));
    assert!(before.iter().any(|name| name.starts_with("sheet-divider")) && before.iter().any(|name| name.starts_with("pane-focus-line")), "a sheet of two panes draws its seam and the line round the focused pane: {before:?}");
    board(cx, handle, &workspace, true);
    let during = lines(&spots(cx, handle, ""));
    assert!(during.is_empty(), "with the Board in front none of the lines over the panes is drawn: {during:?}");
    board(cx, handle, &workspace, false);
    let after = lines(&spots(cx, handle, ""));
    assert_eq!(after, before, "and they are all back when the Board is put away");
}
