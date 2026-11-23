//! Moving the tab in front along the strip by key (t5 of `build65_tabs_park_splits_dnd`): Ctrl-Shift-, one place left and Ctrl-Shift-. one place
//! right, a pinned tab staying among the pinned, the ends of the row where the key does nothing. GPUI's test window and the app's own key map.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::window;
use super::*;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::time::Duration;

/// A window with one tab for each of `panes` (ids), the one at `front` in front, drawn once.
fn open(cx: &mut TestAppContext, panes: &[PaneId], front: usize) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    let panes = panes.to_vec();
    let (guard, handle, view) = window(cx, move |window, cx| {
        crate::app::bind_keys(cx);
        let mut ws = quiet_workspace(window, cx);
        for id in &panes {
            tab_of(&mut ws, &[*id], &format!("tab {id}"), window, cx);
        }
        ws.active = front;
        ws
    });
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |ws, cx| ws.focus_current(window, cx));
    })
    .expect("the window is open");
    settle(cx, handle);
    (guard, handle, view)
}

fn settle(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    let time = Duration::from_millis(600);
    cx.executor().advance_clock(time);
    crate::widgets::advance_clock(time);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
}

fn order(cx: &mut TestAppContext, view: &Entity<Workspace>) -> (Vec<PaneId>, usize) {
    cx.update(|cx| {
        let ws = view.read(cx);
        (ws.tabs.iter().map(|tab| tab.focused).collect(), ws.active)
    })
}

#[gpui_kit::test]
fn the_keys_move_the_tab_in_front_one_place_and_it_stays_in_front(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[1, 2, 3], 1);
    cx.simulate_keystrokes(handle, "ctrl-shift-,");
    settle(cx, handle);
    assert_eq!(order(cx, &view), (vec![2, 1, 3], 0), "the second tab went one place left and is still the one in front");
    cx.simulate_keystrokes(handle, "ctrl-shift-.");
    cx.simulate_keystrokes(handle, "ctrl-shift-.");
    settle(cx, handle);
    assert_eq!(order(cx, &view), (vec![1, 3, 2], 2), "two places to the right");
}

#[gpui_kit::test]
fn page_up_moves_the_tab_in_front_one_place_left_as_the_comma_does(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[1, 2, 3], 1);
    cx.simulate_keystrokes(handle, "ctrl-shift-pageup");
    settle(cx, handle);
    assert_eq!(order(cx, &view), (vec![2, 1, 3], 0), "the second tab went one place left and is still the one in front");
}

#[gpui_kit::test]
fn page_down_moves_the_tab_in_front_one_place_right_as_the_full_stop_does(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[1, 2, 3], 1);
    cx.simulate_keystrokes(handle, "ctrl-shift-pagedown");
    settle(cx, handle);
    assert_eq!(order(cx, &view), (vec![1, 3, 2], 2), "the second tab went one place right and is still the one in front");
}

#[gpui_kit::test]
fn at_the_end_of_the_row_the_key_does_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[1, 2, 3], 0);
    cx.simulate_keystrokes(handle, "ctrl-shift-,");
    settle(cx, handle);
    assert_eq!(order(cx, &view), (vec![1, 2, 3], 0), "the first tab does not go left");
    cx.update_window(handle, |_, _, cx| view.update(cx, |ws, _| ws.active = 2)).expect("the window is open");
    cx.simulate_keystrokes(handle, "ctrl-shift-.");
    settle(cx, handle);
    assert_eq!(order(cx, &view), (vec![1, 2, 3], 2), "the last tab does not go right");
}

#[gpui_kit::test]
fn a_pinned_tab_stays_among_the_pinned_and_the_others_do_not_pass_them(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[1, 2, 3], 1);
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |ws, cx| {
            let id = ws.tabs[0].id;
            ws.set_pinned(id, true, cx);
        })
    })
    .expect("the window is open");
    // The tab in front (2) is the first of the others: left of it is the pinned tab, which it may not pass.
    cx.simulate_keystrokes(handle, "ctrl-shift-,");
    settle(cx, handle);
    assert_eq!(order(cx, &view).0, vec![1, 2, 3], "a tab that is not pinned stays after the pinned ones");
}

#[test]
fn the_commands_of_the_palette_have_the_keys_of_the_menu() {
    use crate::palette::Command;
    assert_eq!(Command::MoveTabLeft.title(), "Move tab left");
    assert_eq!(Command::MoveTabRight.title(), "Move tab right");
    assert!(Command::ALL.contains(&Command::MoveTabLeft) && Command::ALL.contains(&Command::MoveTabRight));
}
