//! The arrows for the panes of the tab in front (`t1`, `pane_keys.rs`): `⌃⌘` and an arrow moves a divider one step, `⌥⇧⌘` and an arrow moves the
//! pane that has the keyboard against the one that lies that way. Through the real key map of the app (`app::bind_keys`), in GPUI's test
//! window, with the keyboard in a pane as it is in use.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::window;
use super::*;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::time::Duration;

type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// A window with one tab of the panes `ids` in a row, the keyboard in the pane `focused`, drawn once.
fn open(cx: &mut TestAppContext, ids: &[PaneId], focused: PaneId) -> Scene {
    let ids = ids.to_vec();
    let (guard, handle, view) = window(cx, move |window, cx| {
        crate::app::bind_keys(cx);
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &ids, "work", window, cx);
        ws.tabs[0].focused = focused;
        ws
    });
    cx.update_window(handle, |_, window, cx| {
        let focus = view.read(cx).panes[&focused].view.read(cx).focus.clone();
        window.focus(&focus, cx);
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

fn press(cx: &mut TestAppContext, handle: AnyWindowHandle, keys: &str) {
    cx.simulate_keystrokes(handle, keys);
    settle(cx, handle);
}

/// The room of the first divider of the tab in front, as the last frame drew it: where it is along its axis.
fn divider_at(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> f32 {
    cx.update(|cx| {
        let divider = workspace.read(cx).layout.dividers.first().expect("a divider").clone();
        match divider.axis {
            Axis::Columns => divider.rect.x,
            Axis::Rows => divider.rect.y,
        }
    })
}

fn leaves(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> Vec<PaneId> {
    cx.update(|cx| workspace.read(cx).tabs[0].root.leaves())
}

/// How far one press moves the first divider of the tab in front: a twentieth of the room its split divides (Rex Beta's `pane.resize` is five per cent of the split;
/// it was a fixed 24 points, which is a twentieth of a window 480 points wide and a sliver of any other).
fn step_of(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> f32 {
    cx.update(|cx| {
        let divider = workspace.read(cx).layout.dividers.first().expect("a divider").clone();
        let room = match divider.axis {
            Axis::Columns => divider.parent.w,
            Axis::Rows => divider.parent.h,
        };
        crate::layout::RESIZE_SHARE * (room - GAP)
    })
}

// Mended to the new fact (zone S6): the step of the key is a share of the room of the split, not 24 points; the two lines that read `RESIZE_STEP` read `step_of`.
#[gpui_kit::test]
fn control_command_and_an_arrow_moves_the_divider_one_step_the_way_of_the_arrow(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, &[1, 2], 1);
    let start = divider_at(cx, &workspace);
    let step = step_of(cx, &workspace);
    assert!((step - 24.0).abs() > 4.0, "the window is wide enough for a twentieth to be told from the old 24 points: {step}");
    press(cx, handle, "cmd-ctrl-right");
    let right = divider_at(cx, &workspace);
    assert!((right - start - step).abs() <= 1.0, "a step to the right: {start} -> {right}, a step is {step}");
    press(cx, handle, "cmd-ctrl-left");
    press(cx, handle, "cmd-ctrl-left");
    let left = divider_at(cx, &workspace);
    assert!((start - left - step).abs() <= 1.0, "the divider went back and a step further: {start} -> {left}, a step is {step}");
    // The panes are the same panes in the same order.
    assert_eq!(leaves(cx, &workspace), [1, 2]);
}

#[gpui_kit::test]
fn the_pane_with_no_neighbour_that_way_moves_the_divider_on_its_other_side(cx: &mut TestAppContext) {
    // The pane at the right has the window's edge at its right: the arrow to the right pulls the divider on its left, so the pane shrinks,
    // and the arrow to the left pushes it, so the pane grows.
    let (_guard, handle, workspace) = open(cx, &[1, 2], 2);
    let start = divider_at(cx, &workspace);
    press(cx, handle, "cmd-ctrl-left");
    let grown = divider_at(cx, &workspace);
    assert!(grown < start, "the divider went left: {start} -> {grown}");
    press(cx, handle, "cmd-ctrl-right");
    press(cx, handle, "cmd-ctrl-right");
    assert!(divider_at(cx, &workspace) > start, "and right of where it began");
}

#[gpui_kit::test]
fn a_divider_stops_where_the_pane_beside_it_is_the_least_it_may_be(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, &[1, 2], 1);
    for _ in 0..80 {
        cx.simulate_keystrokes(handle, "cmd-ctrl-right");
        // Each press reads the arrangement of the frame that the person saw, so a frame is drawn between two.
        cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
    }
    settle(cx, handle);
    let (second, first) = cx.update(|cx| {
        let layout = &workspace.read(cx).layout;
        (layout.rect_of(2).expect("pane 2"), layout.rect_of(1).expect("pane 1"))
    });
    assert!(second.w >= crate::layout::MIN_PANE - 1.0, "the pane is not squeezed out: {second:?}");
    assert!(second.w <= crate::layout::MIN_PANE + 1.0, "and it has been taken to its least: {second:?} (the first has {first:?})");
    // One more press changes nothing, and the tab is still saved as it is (no change, no touch).
    let at = divider_at(cx, &workspace);
    press(cx, handle, "cmd-ctrl-right");
    assert_eq!(divider_at(cx, &workspace), at);
}

#[gpui_kit::test]
fn an_arrow_across_the_split_changes_nothing(cx: &mut TestAppContext) {
    // Two panes side by side have no divider above or below either of them.
    let (_guard, handle, workspace) = open(cx, &[1, 2], 1);
    let start = divider_at(cx, &workspace);
    for keys in ["cmd-ctrl-up", "cmd-ctrl-down", "cmd-alt-shift-up", "cmd-alt-shift-down"] {
        press(cx, handle, keys);
    }
    assert_eq!(divider_at(cx, &workspace), start);
    assert_eq!(leaves(cx, &workspace), [1, 2]);
}

#[gpui_kit::test]
fn a_lone_pane_has_nothing_to_resize_or_to_pass(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, &[1], 1);
    for keys in ["cmd-ctrl-left", "cmd-ctrl-right", "cmd-ctrl-up", "cmd-ctrl-down", "cmd-alt-shift-left", "cmd-alt-shift-right"] {
        press(cx, handle, keys);
    }
    assert_eq!(leaves(cx, &workspace), [1]);
}

#[gpui_kit::test]
fn option_shift_command_and_an_arrow_moves_the_pane_past_its_neighbour_and_keeps_the_keyboard_in_it(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, &[1, 2], 1);
    press(cx, handle, "cmd-alt-shift-right");
    assert_eq!(leaves(cx, &workspace), [2, 1], "pane 1 passed pane 2");
    assert_eq!(cx.update(|cx| workspace.read(cx).tabs[0].focused), 1, "the keyboard stays in the pane that moved");
    // Back with the arrow the other way.
    press(cx, handle, "cmd-alt-shift-left");
    assert_eq!(leaves(cx, &workspace), [1, 2]);
    // And down, where there is no pane below: nothing.
    press(cx, handle, "cmd-alt-shift-down");
    assert_eq!(leaves(cx, &workspace), [1, 2]);
}

#[gpui_kit::test]
fn the_move_is_the_one_rule_of_the_drag_and_the_menu_and_keeps_every_pane_running(cx: &mut TestAppContext) {
    // Three panes in a row: the middle one goes left past the first, and no pane is added or taken from the window by it.
    let (_guard, handle, workspace) = open(cx, &[1, 2, 3], 2);
    press(cx, handle, "cmd-alt-shift-left");
    let (panes, tabs, active) = cx.update(|cx| {
        let ws = workspace.read(cx);
        (ws.panes.len(), ws.tabs.len(), ws.active)
    });
    assert_eq!((panes, tabs, active), (3, 1, 0));
    let mut seen = leaves(cx, &workspace);
    seen.sort();
    assert_eq!(seen, [1, 2, 3]);
    assert_eq!(leaves(cx, &workspace)[0], 2, "it is first now");
}

#[gpui_kit::test]
fn a_zoomed_pane_has_no_neighbour_to_pass_and_no_divider_to_move(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, &[1, 2], 1);
    cx.update(|cx| workspace.update(cx, |ws, cx| {
        ws.tabs[0].zoomed = Some(1);
        cx.notify();
    }));
    settle(cx, handle);
    let before = cx.update(|cx| workspace.read(cx).tabs[0].root.clone());
    for keys in ["cmd-ctrl-right", "cmd-alt-shift-right"] {
        press(cx, handle, keys);
    }
    let after = cx.update(|cx| workspace.read(cx).tabs[0].root.clone());
    assert_eq!(format!("{before:?}"), format!("{after:?}"), "nothing moved while a pane fills the tab");
}
