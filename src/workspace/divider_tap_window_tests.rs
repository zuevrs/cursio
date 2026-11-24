//! The soft tap of the trackpad when a dragged divider has just taken the middle (b3438; Rex Beta gives one `NSHapticFeedbackManager` alignment tap for each snap, with the snap
//! of ten points that `pane_divider.rs` has). GPUI has no haptic call of its own, so the tap is the one call that the rail's pull already makes (`macos::tap`), asked from
//! `drag_divider` only on the move that takes the divider to the middle, once for each time, and only where the rail's `haptics` switch allows it. The window is GPUI's test
//! platform, where the tap is never made: the drag keeps the count of the taps it asked for, and the tests read it.

use super::door_tests::{quiet_workspace, tab_of};
use super::pane_divider::{CAPTURE, STAY, takes_the_middle};
use super::popover_kit::window;
use super::*;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, InputEvent as _, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, TestAppContext, point};

const A: PaneId = 311;
const B: PaneId = 312;

#[test]
fn a_tap_is_for_the_move_that_takes_the_middle_and_moves_the_divider_there_and_for_no_other() {
    // The divider was off the middle and the pointer took it there: the tap.
    assert!(takes_the_middle(false, true, 0.62, 0.5));
    // A divider that is held at the middle stays there, wherever the pointer is within the stay: no second tap.
    assert!(!takes_the_middle(true, true, 0.5, 0.5));
    // A divider that is not at the middle, or that leaves it, taps nothing.
    assert!(!takes_the_middle(false, false, 0.62, 0.64));
    assert!(!takes_the_middle(true, false, 0.5, 0.57));
    // A divider that was picked up at the middle is where it was: it was not taken there, and a tap says that something moved.
    assert!(!takes_the_middle(false, true, 0.5, 0.5));
}

fn open(cx: &mut TestAppContext, haptics: bool) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    let (guard, handle, view) = window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.config.rail.haptics = haptics;
        tab_of(&mut ws, &[A, B], "taps", window, cx);
        ws
    });
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
    (guard, handle, view)
}

/// The middle of the first divider's gap, in the window's own points.
fn middle(cx: &mut TestAppContext, view: &Entity<Workspace>) -> (f32, f32) {
    cx.update(|cx| {
        let rect = view.read(cx).layout.dividers.first().expect("the tab has a divider").rect;
        (f32::from(crate::scale::px(rect.x + rect.w / 2.0)), f32::from(crate::scale::px(rect.y + rect.h / 2.0)))
    })
}

fn press(cx: &mut TestAppContext, handle: AnyWindowHandle, (x, y): (f32, f32)) {
    cx.update_window(handle, |_, window, cx| {
        let event = MouseDownEvent { button: MouseButton::Left, position: point(gpui_kit::px(x), gpui_kit::px(y)), modifiers: Default::default(), click_count: 1, first_mouse: false };
        window.dispatch_event(event.to_platform_input(), cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
}

fn drag_to(cx: &mut TestAppContext, handle: AnyWindowHandle, (x, y): (f32, f32)) {
    cx.update_window(handle, |_, window, cx| {
        let event = MouseMoveEvent { position: point(gpui_kit::px(x), gpui_kit::px(y)), pressed_button: Some(MouseButton::Left), modifiers: Default::default() };
        window.dispatch_event(event.to_platform_input(), cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
}

fn release(cx: &mut TestAppContext, handle: AnyWindowHandle, (x, y): (f32, f32)) {
    cx.update_window(handle, |_, window, cx| {
        let event = MouseUpEvent { button: MouseButton::Left, position: point(gpui_kit::px(x), gpui_kit::px(y)), modifiers: Default::default(), click_count: 1 };
        window.dispatch_event(event.to_platform_input(), cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
}

/// How many taps the drag that is held has asked for.
fn taps(cx: &mut TestAppContext, view: &Entity<Workspace>) -> u32 {
    cx.update(|cx| view.read(cx).drag.as_ref().map_or(0, |drag| drag.taps))
}

#[gpui_kit::test]
fn the_divider_taps_once_each_time_the_drag_takes_it_to_the_middle_and_not_while_it_is_held_there(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, true);
    let at = middle(cx, &view);
    // The divider is picked up at the middle: it is where it was, and nothing is tapped for it.
    press(cx, handle, at);
    drag_to(cx, handle, (at.0 + CAPTURE / 2.0, at.1));
    assert_eq!(taps(cx, &view), 0, "a divider that was already at the middle is not taken there");
    // Away from the middle, then back into the reach of it: the divider takes the middle, and that is one tap.
    drag_to(cx, handle, (at.0 + 120.0, at.1));
    assert_eq!(taps(cx, &view), 0, "a divider that is pulled away from the middle taps nothing");
    drag_to(cx, handle, (at.0 + CAPTURE / 2.0, at.1));
    assert_eq!(taps(cx, &view), 1, "the pointer came to the middle and the divider took it");
    // Held there, however the hand shakes within the stay: no tap more.
    drag_to(cx, handle, (at.0 + STAY - 2.0, at.1));
    drag_to(cx, handle, (at.0 - STAY + 2.0, at.1));
    drag_to(cx, handle, (at.0 + 1.0, at.1));
    assert_eq!(taps(cx, &view), 1, "the divider is held at the middle: the shaking of the hand is not a snap");
    // Out past the stay and back: a second snap, a second tap.
    drag_to(cx, handle, (at.0 + STAY + 30.0, at.1));
    drag_to(cx, handle, (at.0 + 2.0, at.1));
    assert_eq!(taps(cx, &view), 2, "it took the middle again");
    release(cx, handle, (at.0 + 2.0, at.1));
}

#[gpui_kit::test]
fn the_rails_switch_for_the_taps_turns_the_divider_s_off_too(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, false);
    let at = middle(cx, &view);
    press(cx, handle, at);
    drag_to(cx, handle, (at.0 + 120.0, at.1));
    drag_to(cx, handle, (at.0 + CAPTURE / 2.0, at.1));
    assert_eq!(taps(cx, &view), 0, "with the taps off the divider takes the middle all the same, and nothing is tapped");
    let ratio = cx.update(|cx| view.read(cx).tabs[0].root.ratio_at(&[]).expect("the split has a ratio"));
    assert!((ratio - 0.5).abs() < 0.001, "and it is at the middle: {ratio}");
    release(cx, handle, (at.0 + CAPTURE / 2.0, at.1));
}
