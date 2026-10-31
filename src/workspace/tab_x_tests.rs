//! The x of a tab (`build96_tabs_panes_keys_moves`, t2; Tern 0.9.8): it is drawn on the tab that is pointed at AND on the tab in front, in the
//! strip and in the list, and it stands where it stood. What a script can check of a picture is where things are, so each x has a name
//! (`tab-close-N` in the strip, `side-close-N` in the list) and the tests say that the x of the tab in front is where the x of any other
//! tab is in its chip; that it is drawn at rest is the rule `bar::close_at_rest` and the pictures of the golden scenes.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::{click, spots, window};
use super::*;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::time::Duration;

type Opened = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>, crate::widgets::TestStepClockGuard);

/// Where a tab goes when another closes is motion, and the motion has a clock of its own that a test steps by hand: what a click leaves is read
/// after the clock has been moved on, never after however long the wall took.
fn settle(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    let time = Duration::from_millis(600);
    cx.executor().advance_clock(time);
    crate::widgets::advance_clock(time);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
}

/// A window of 1000 x 700 with one tab for each of `panes`, the first in front, the tabs in the list when `vertical`.
fn open(cx: &mut TestAppContext, panes: &[PaneId], vertical: bool) -> Opened {
    let clock = crate::widgets::step_clock_in_test();
    let panes = panes.to_vec();
    let (guard, handle, view) = window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        for id in &panes {
            tab_of(&mut ws, &[*id], &format!("tab {id}"), window, cx);
        }
        ws.active = 0;
        ws.config.tabs = if vertical { crate::config::TabsLayout::Vertical } else { crate::config::TabsLayout::Horizontal };
        ws
    });
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(1000.0), gpui_kit::px(700.0)));
        window.bounds_changed(cx);
        view.update(cx, |ws, cx| ws.focus_current(window, cx));
        window.render_frame(cx);
    })
    .expect("the window is open");
    (guard, handle, view, clock)
}

/// The panes of the tabs, in the order of the row.
fn row(cx: &mut TestAppContext, view: &Entity<Workspace>) -> Vec<PaneId> {
    cx.update(|cx| view.read(cx).tabs.iter().map(|tab| tab.focused).collect())
}

/// How far the right edge of the x is inside the right edge of its tab, and the x's width and height: where an x stands in the tab it is on.
fn x_in_its_tab(boxes: &std::collections::BTreeMap<String, [f32; 4]>, tab: &str, x: &str) -> [f32; 3] {
    let (tab, x) = (boxes[tab], boxes[x]);
    [(tab[0] + tab[2]) - (x[0] + x[2]), x[2], x[3]]
}

#[test]
fn the_x_is_drawn_at_rest_on_the_tab_in_front_and_with_the_pointer_on_the_others() {
    assert!(bar::close_at_rest(true), "the tab that is open has its x");
    assert!(!bar::close_at_rest(false), "a tab that is not open has it when the pointer is on it");
}

#[gpui_kit::test]
fn every_tab_of_the_strip_has_an_x_with_a_name_and_it_closes_that_tab_and_no_other(cx: &mut TestAppContext) {
    let (_guard, handle, view, _clock) = open(cx, &[1, 2, 3], false);
    let boxes = spots(cx, handle, "tab-");
    for ix in 0..3 {
        assert!(boxes.contains_key(&format!("tab-close-{ix}")), "tab {ix} has its x; the names: {:?}", boxes.keys().collect::<Vec<_>>());
    }
    click(cx, handle, "tab-close-", "tab-close-2");
    settle(cx, handle);
    assert_eq!(row(cx, &view), vec![1, 2], "the x of the last tab closed the last tab");
    click(cx, handle, "tab-close-", "tab-close-0");
    settle(cx, handle);
    assert_eq!(row(cx, &view), vec![2], "the x of the tab in front closed it, and the one that was left is in front");
}

#[gpui_kit::test]
fn the_x_of_the_tab_in_front_stands_in_its_tab_where_the_x_of_another_tab_does_in_its_own(cx: &mut TestAppContext) {
    let (_guard, handle, _view, _clock) = open(cx, &[1, 2, 3], false);
    let boxes = spots(cx, handle, "tab-");
    let front = x_in_its_tab(&boxes, "tab-0", "tab-close-0");
    let other = x_in_its_tab(&boxes, "tab-1", "tab-close-1");
    assert_eq!(front, other, "the x of the tab in front is as far in, as wide and as tall as the x of the tab behind it");
}

#[gpui_kit::test]
fn every_row_of_the_list_has_an_x_and_the_one_of_the_row_in_front_stands_where_the_others_do(cx: &mut TestAppContext) {
    let (_guard, handle, view, _clock) = open(cx, &[1, 2, 3], true);
    let boxes = spots(cx, handle, "side-");
    for ix in 0..3 {
        assert!(boxes.contains_key(&format!("side-close-{ix}")), "row {ix} has its x; the names: {:?}", boxes.keys().collect::<Vec<_>>());
    }
    let front = x_in_its_tab(&boxes, "side-tab-0", "side-close-0");
    let other = x_in_its_tab(&boxes, "side-tab-1", "side-close-1");
    assert_eq!(front, other, "the x of the row in front stands as the x of another row does");
    click(cx, handle, "side-close-", "side-close-0");
    settle(cx, handle);
    assert_eq!(row(cx, &view), vec![2, 3], "the x of the row in front closed it");
}
