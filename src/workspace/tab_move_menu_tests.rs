//! The menu of a tab has the lines that move it (zone S2, Rex Beta has `Move tab left` and `Move tab right` in the menu of a tab and `up` and `down` in the list): the words are the palette commands' own,
//! the first tab has no left (no up) and the last has no right (no down), a pinned tab does not go out of the pinned, and the line moves the tab it was asked on, not the one in front.
//! The item list is read by the names scripts know the lines by, and a press goes through the real input path.

use super::door_tests::{quiet_workspace, tab_of};
use super::plus_door_tests::{right_press, top_of};
use super::popover_kit::{click, drawn, window};
use super::sidebar::{TabDo, closes_some, move_lines, tab_menu_items, tab_menu_lines, with_close_lines_set, with_mute_line};
use super::*;
use crate::config::{NewTabOpens, TabsLayout};
use gpui_kit::TestAppContext;
use gpui_kit::test::TestWindowExt as _;

/// The menu of a tab that is not pinned and is in a project, as it is shown: the lines, each with whether it can be pressed, when the tab is `muted` or not and has a place to go `back` and `forward`.
fn menu(by_list: bool, muted: bool, back: bool, forward: bool) -> Vec<(&'static str, &'static str, TabDo, bool)> {
    tab_menu_lines(with_mute_line(tab_menu_items(false, false, true, by_list), muted), by_list, back, forward)
}

/// The lines of that menu that move the tab, for a tab at `ix` of `len` tabs, none pinned: the words, the name of the line and whether it can be pressed.
fn moves(by_list: bool, ix: usize, len: usize) -> Vec<(&'static str, &'static str, bool)> {
    let pinned = vec![false; len];
    let (back, forward) = (tabs::can_step(&pinned, ix, -1), tabs::can_step(&pinned, ix, 1));
    menu(by_list, false, back, forward)
        .into_iter()
        .filter(|(_, _, what, _)| matches!(what, TabDo::MoveBack | TabDo::MoveForward))
        .map(|(label, key, _, on)| (label, key, on))
        .collect()
}

#[test]
fn the_item_list_of_the_first_a_middle_and_the_last_tab_has_both_moves_and_only_the_one_with_a_place_can_be_pressed() {
    // Along the strip: the words are the palette's `Move tab left` and `Move tab right`.
    assert_eq!(moves(false, 0, 3), [("Move tab left", "move-left", false), ("Move tab right", "move-right", true)], "the first tab has no left");
    assert_eq!(moves(false, 1, 3), [("Move tab left", "move-left", true), ("Move tab right", "move-right", true)], "a middle tab has both");
    assert_eq!(moves(false, 2, 3), [("Move tab left", "move-left", true), ("Move tab right", "move-right", false)], "the last tab has no right");
    // In the list at the side the same two are up and down.
    assert_eq!(moves(true, 0, 3), [("Move tab up", "move-up", false), ("Move tab down", "move-down", true)], "the first row has no up");
    assert_eq!(moves(true, 1, 3), [("Move tab up", "move-up", true), ("Move tab down", "move-down", true)], "a middle row has both");
    assert_eq!(moves(true, 2, 3), [("Move tab up", "move-up", true), ("Move tab down", "move-down", false)], "the last row has no down");
    // A tab that stands alone has no place to go either way, and the lines are there all the same.
    assert_eq!(moves(false, 0, 1), [("Move tab left", "move-left", false), ("Move tab right", "move-right", false)]);
}

#[test]
fn the_moves_stand_after_the_line_that_mutes_the_tab_and_before_the_lines_that_close_it() {
    for by_list in [false, true] {
        let lines = menu(by_list, false, true, false);
        let at = |what: TabDo| lines.iter().position(|(_, _, line, _)| *line == what).expect("the line is there");
        assert!(lines.iter().all(|(_, _, what, on)| *on || *what == TabDo::MoveForward), "no other line is held back, and only the one that was asked to be");
        assert_eq!(at(TabDo::MoveForward), at(TabDo::MoveBack) + 1, "the two stand together, back first");
        assert!(at(TabDo::Pin) < at(TabDo::Mute) && at(TabDo::Mute) < at(TabDo::MoveBack), "after Pin tab and Mute tab");
        assert!(at(TabDo::MoveForward) < at(TabDo::Close), "before the lines that close");
        // A tab that is muted has the line that lets it speak where Mute tab stood, and the moves stay after it.
        let muted = menu(by_list, true, true, true);
        let unmute = muted.iter().position(|(_, _, what, _)| *what == TabDo::Unmute).expect("Unmute tab is there");
        assert_eq!(muted[unmute + 1].2, TabDo::MoveBack, "the moves follow Unmute tab");
        // The lines that were there before are all still there, in the order they had.
        let before: Vec<_> = with_mute_line(tab_menu_items(false, false, true, by_list), false).into_iter().map(|(_, key, _)| key).collect();
        let kept: Vec<_> = lines.iter().map(|(_, key, _, _)| *key).filter(|key| !key.starts_with("move-")).collect();
        assert_eq!(kept, before);
    }
    let words = move_lines(false, true, true).map(|(label, _, _, _)| label);
    assert_eq!(words, [Command::MoveTabLeft.label(), Command::MoveTabRight.label()], "the words of the palette's commands");
    let words = move_lines(true, true, true).map(|(label, _, _, _)| label);
    assert_eq!(words, [Command::MoveTabUp.label(), Command::MoveTabDown.label()]);
}

/// Three tabs, alpha, beta and gamma (panes 11, 12 and 13), along the top or at the side, with alpha in front.
fn three_tabs(cx: &mut TestAppContext, layout: TabsLayout) -> (crate::probe::WindowGuard, gpui_kit::AnyWindowHandle, gpui_kit::Entity<Workspace>) {
    let made = window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.config.tabs = layout;
        ws.config.new_tab = Some(NewTabOpens::Terminal);
        tab_of(&mut ws, &[11], "alpha", window, cx);
        tab_of(&mut ws, &[12], "beta", window, cx);
        tab_of(&mut ws, &[13], "gamma", window, cx);
        ws
    });
    cx.update_window(made.1, |_, window, cx| window.render_frame(cx)).expect("the window is open");
    made
}

/// The names of the tabs, in the order they stand in, and the name of the tab in front.
fn order(cx: &mut TestAppContext, workspace: &gpui_kit::Entity<Workspace>) -> (Vec<String>, String) {
    workspace.read_with(cx, |ws, _| {
        let name = |tab: &Tab| tab.name.clone().unwrap_or_default();
        (ws.tabs.iter().map(name).collect(), name(&ws.tabs[ws.active]))
    })
}

#[gpui_kit::test]
fn a_line_of_the_menu_of_a_tab_in_the_strip_moves_that_tab_a_place_and_the_ends_do_not_move(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = three_tabs(cx, TabsLayout::Horizontal);
    assert_eq!(order(cx, &workspace).0, ["alpha", "beta", "gamma"]);
    right_press(cx, handle, "tab-1");
    let lines = drawn(cx, handle, "tab-menu-");
    assert!(lines.contains(&"tab-menu-move-left".to_string()) && lines.contains(&"tab-menu-move-right".to_string()), "the menu of a tab has both lines: {lines:?}");
    assert!(!lines.contains(&"tab-menu-move-up".to_string()), "and not the words of the list: {lines:?}");
    assert!(top_of("tab-menu-mute") < top_of("tab-menu-move-left"), "after Mute tab");
    assert!(top_of("tab-menu-move-left") < top_of("tab-menu-move-right"), "left, then right");
    assert!(top_of("tab-menu-move-right") < top_of("tab-menu-close"), "and before the lines that close");
    click(cx, handle, "tab-menu-", "tab-menu-move-left");
    assert_eq!(order(cx, &workspace), (vec!["beta".into(), "alpha".into(), "gamma".into()], "alpha".into()), "beta went left, and the tab in front is still alpha");
    // Beta is the first tab now: it has no left, and a press on the line moves nothing.
    right_press(cx, handle, "tab-0");
    click(cx, handle, "tab-menu-", "tab-menu-move-left");
    assert_eq!(order(cx, &workspace).0, ["beta", "alpha", "gamma"], "the first tab does not move left");
    // A press on a line that cannot be pressed leaves the menu up: it is put away before the next is asked for.
    cx.update(|cx| {
        workspace.update(cx, |ws, cx| {
            ws.sidebar.menu = None;
            cx.notify();
        })
    });
    // Gamma is the last: no right.
    right_press(cx, handle, "tab-2");
    click(cx, handle, "tab-menu-", "tab-menu-move-right");
    assert_eq!(order(cx, &workspace).0, ["beta", "alpha", "gamma"], "the last tab does not move right");
    click(cx, handle, "tab-menu-", "tab-menu-move-left");
    assert_eq!(order(cx, &workspace).0, ["beta", "gamma", "alpha"], "but it goes left");
    right_press(cx, handle, "tab-0");
    click(cx, handle, "tab-menu-", "tab-menu-move-right");
    assert_eq!(order(cx, &workspace).0, ["gamma", "beta", "alpha"], "and the first goes right");
}

#[gpui_kit::test]
fn a_line_of_the_menu_of_a_row_of_the_list_moves_that_row_up_or_down_inside_its_group(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = three_tabs(cx, TabsLayout::Vertical);
    right_press(cx, handle, "side-tab-1");
    let lines = drawn(cx, handle, "tab-menu-");
    assert!(lines.contains(&"tab-menu-move-up".to_string()) && lines.contains(&"tab-menu-move-down".to_string()), "the menu of a row has both lines: {lines:?}");
    assert!(!lines.contains(&"tab-menu-move-left".to_string()), "and not the words of the strip: {lines:?}");
    click(cx, handle, "tab-menu-", "tab-menu-move-down");
    assert_eq!(order(cx, &workspace), (vec!["alpha".into(), "gamma".into(), "beta".into()], "alpha".into()), "beta went down, and the tab in front is still alpha");
    right_press(cx, handle, "side-tab-2");
    click(cx, handle, "tab-menu-", "tab-menu-move-down");
    assert_eq!(order(cx, &workspace).0, ["alpha", "gamma", "beta"], "the last row does not move down");
    click(cx, handle, "tab-menu-", "tab-menu-move-up");
    assert_eq!(order(cx, &workspace).0, ["alpha", "beta", "gamma"], "but it goes up");
    right_press(cx, handle, "side-tab-0");
    click(cx, handle, "tab-menu-", "tab-menu-move-up");
    assert_eq!(order(cx, &workspace), (vec!["alpha".into(), "beta".into(), "gamma".into()], "alpha".into()), "the first row does not move up");
}

#[test]
fn a_pinned_tab_has_no_place_past_the_pinned_and_one_that_is_not_has_none_into_them() {
    // Two pinned and three that are not: the second pinned has no right, the first that is not has no left, and the ends have one side.
    let pinned = [true, true, false, false, false];
    let can = |ix| (tabs::can_step(&pinned, ix, -1), tabs::can_step(&pinned, ix, 1));
    assert_eq!(can(0), (false, true));
    assert_eq!(can(1), (true, false), "the last pinned tab cannot go among the rest");
    assert_eq!(can(2), (false, true), "and the first of the rest cannot go among the pinned");
    assert_eq!(can(3), (true, true));
    assert_eq!(can(4), (true, false));
    // Out of range there is nothing to move.
    assert_eq!(can(9), (false, false));
}

#[test]
fn the_lines_that_close_other_tabs_are_there_all_the_same_and_not_pressed_where_they_would_close_none() {
    let pressable = |lines: &[(&'static str, &'static str, TabDo, bool)], what: TabDo| lines.iter().find(|line| line.2 == what).map(|line| line.3);
    let shown = |order: &[usize], pinned: &[bool], keep: usize| {
        let (others, after) = closes_some(order, pinned, keep);
        let lines = with_close_lines_set(menu(false, false, true, true), others, after);
        (pressable(&lines, TabDo::CloseOthers), pressable(&lines, TabDo::CloseAfter), pressable(&lines, TabDo::Close))
    };
    // The only tab of the window has no other and none after it; its own line closes it all the same.
    assert_eq!(shown(&[0], &[false], 0), (Some(false), Some(false), Some(true)));
    // Three tabs: the first has the others and those after it, a middle one both, the last has the others and none after it.
    assert_eq!(shown(&[0, 1, 2], &[false; 3], 0), (Some(true), Some(true), Some(true)));
    assert_eq!(shown(&[0, 1, 2], &[false; 3], 1), (Some(true), Some(true), Some(true)));
    assert_eq!(shown(&[0, 1, 2], &[false; 3], 2), (Some(true), Some(false), Some(true)));
    // The pinned tabs are left by both: a tab with only a pinned one beside it has nothing to close, and one with a pinned tab after it has the others but none after it.
    assert_eq!(shown(&[0, 1], &[true, false], 1), (Some(false), Some(false), Some(true)));
    assert_eq!(shown(&[0, 1, 2], &[false, false, true], 1), (Some(true), Some(false), Some(true)));
    // The list at the side counts the tabs in the order it shows them: the tab that stands last in the list has none after it, whatever its place among the tabs.
    assert_eq!(shown(&[2, 0, 1], &[false; 3], 1), (Some(true), Some(false), Some(true)));
    assert_eq!(shown(&[2, 0, 1], &[false; 3], 2), (Some(true), Some(true), Some(true)));
}
