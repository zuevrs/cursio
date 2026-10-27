//! The strip that comes to the pane that has the keyboard, in a window (t5 of `build65_tabs_park_splits_dnd`): it begins at the end of the pane's top
//! edge that the old pane lies at, grows in .26 s and is gone after half a second. GPUI's test window on the test clock.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::{spots, window};
use super::*;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::time::Duration;

fn open(cx: &mut TestAppContext) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    let (guard, handle, view) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1, 2], "two", window, cx);
        ws
    });
    go_to(cx, handle, &view, 1);
    (guard, handle, view)
}

fn go_to(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, pane: PaneId) {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |ws, cx| {
            ws.tabs[0].focused = pane;
            ws.focus_current(window, cx);
        })
    })
    .expect("the window is open");
}

/// The strip is eased on the motion clock, which in a test runs on with the wall unless it is pinned (`step_clock_in_test`): pinned, it moves only by this.
fn pass(cx: &mut TestAppContext, time: Duration) {
    cx.executor().advance_clock(time);
    crate::widgets::advance_clock(time);
    cx.run_until_parked();
}

fn stripe(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Option<[f32; 4]> {
    spots(cx, handle, "focus-stripe").remove("focus-stripe")
}

fn rect(cx: &mut TestAppContext, view: &Entity<Workspace>, pane: PaneId) -> crate::layout::Rect {
    cx.update(|cx| view.read(cx).layout.rect_of(pane)).expect("the pane is drawn")
}

#[gpui_kit::test]
fn the_keyboard_going_right_brings_a_strip_that_grows_from_the_left_end_of_the_new_pane_and_goes(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, view) = open(cx);
    assert!(stripe(cx, handle).is_none(), "nothing has moved yet");
    go_to(cx, handle, &view, 2);
    let pane = rect(cx, &view, 2);
    let (left, full) = (pane.x + CARD_RADIUS, pane.w - 2.0 * CARD_RADIUS);
    let begun = stripe(cx, handle).expect("a strip is drawn as the keyboard goes to the other pane");
    assert!((begun[0] - left).abs() < 0.5 && begun[2] < 1.0, "it begins at the left end with no length: {begun:?}");
    assert!((begun[1] - (pane.y + 1.0)).abs() < 0.5, "a point inside the top edge: {begun:?}");
    pass(cx, Duration::from_millis(40));
    let grown = stripe(cx, handle).expect("on its way");
    assert!(grown[2] > 4.0 && grown[2] < full - 1.0 && (grown[0] - left).abs() < 0.5, "it has grown, still from the left end: {grown:?}");
    pass(cx, Duration::from_millis(240));
    let whole = stripe(cx, handle).expect("it holds when it has grown");
    assert!((whole[2] - full).abs() < 0.5, "the whole length of the edge between the corners: {whole:?} of {full}");
    pass(cx, Duration::from_millis(400));
    assert!(stripe(cx, handle).is_none(), "and it is gone");
}

#[gpui_kit::test]
fn the_keyboard_going_left_brings_a_strip_that_grows_from_the_right_end(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, view) = open(cx);
    go_to(cx, handle, &view, 2);
    pass(cx, Duration::from_millis(700));
    assert!(stripe(cx, handle).is_none());
    go_to(cx, handle, &view, 1);
    let pane = rect(cx, &view, 1);
    let right = pane.x + pane.w - CARD_RADIUS;
    assert!(stripe(cx, handle).is_some(), "a strip begins");
    pass(cx, Duration::from_millis(40));
    let grown = stripe(cx, handle).expect("on its way");
    assert!((grown[0] + grown[2] - right).abs() < 0.5 && grown[2] > 4.0, "its right end stays at the right end of the edge: {grown:?} (edge ends at {right})");
}
