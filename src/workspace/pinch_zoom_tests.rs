//! The pinch that zooms a pane (b3489), in a window of GPUI's test platform: a run of pinch events of a trackpad through the window's real input path, a frame drawn after each, as a screen does
//! it. Fingers that spread zoom the pane in front, fingers that close put the zoomed one back, and a pinch that does not go far enough does nothing.

use super::door_tests::{quiet_workspace, tab_of};
use super::*;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, InputEvent as _, Modifiers, PinchEvent, TestAppContext, TouchPhase};

type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// A window with one tab of the panes `panes`.
fn open(cx: &mut TestAppContext, panes: &[PaneId]) -> Scene {
    let guard = crate::probe::lock_window();
    let (handle, view) = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |window, cx| {
            cx.new(|cx| {
                let mut ws = quiet_workspace(window, cx);
                tab_of(&mut ws, panes, "the panes", window, cx);
                ws.active = 0;
                ws
            })
        })
        .expect("a window")
    });
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
    (guard, handle, view)
}

/// One event of a pinch at the middle of the window: `by` is how much the fingers came apart (more than 0) or together (less) since the last one.
fn pinch(cx: &mut TestAppContext, handle: AnyWindowHandle, phase: TouchPhase, by: f32) {
    cx.update_window(handle, |_, window, cx| {
        let event = PinchEvent { position: gpui_kit::point(gpui_kit::px(300.0), gpui_kit::px(300.0)), delta: by, modifiers: Modifiers::none(), phase };
        window.dispatch_event(event.to_platform_input(), cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
}

/// A whole pinch: the fingers come down, move by each of `steps`, and lift.
fn gesture(cx: &mut TestAppContext, handle: AnyWindowHandle, steps: &[f32]) {
    pinch(cx, handle, TouchPhase::Started, 0.0);
    for by in steps {
        pinch(cx, handle, TouchPhase::Moved, *by);
    }
    pinch(cx, handle, TouchPhase::Ended, 0.0);
}

fn zoomed(cx: &mut TestAppContext, view: &Entity<Workspace>) -> bool {
    view.read_with(cx, |ws, _| ws.tabs[ws.active].zoomed.is_some())
}

#[gpui_kit::test]
fn fingers_that_spread_zoom_the_pane_in_front_and_fingers_that_close_put_it_back(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[100, 101]);
    assert!(!zoomed(cx, &view), "nothing is zoomed to begin with");
    gesture(cx, handle, &[0.15, 0.15, 0.15]);
    assert!(zoomed(cx, &view), "a pinch that spreads zooms the pane");
    gesture(cx, handle, &[0.15, 0.15]);
    assert!(zoomed(cx, &view), "a pinch that spreads again leaves it zoomed");
    gesture(cx, handle, &[-0.15, -0.15, -0.15]);
    assert!(!zoomed(cx, &view), "a pinch that closes puts it back");
    gesture(cx, handle, &[-0.15, -0.15, -0.15]);
    assert!(!zoomed(cx, &view), "and again leaves it where it is");
}

#[gpui_kit::test]
fn a_pinch_that_does_not_go_far_does_nothing_and_one_gesture_zooms_once(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[100, 101]);
    gesture(cx, handle, &[0.04, 0.03, -0.02, 0.05]);
    assert!(!zoomed(cx, &view), "a tremor of the fingers is no pinch");
    // One gesture that goes on and on is one zoom: the fingers that close after it was made, within the same gesture, do not put it back.
    pinch(cx, handle, TouchPhase::Started, 0.0);
    for by in [0.2, 0.2, 0.2, -0.3, -0.3, -0.3] {
        pinch(cx, handle, TouchPhase::Moved, by);
    }
    assert!(zoomed(cx, &view), "the zoom of a gesture stays until the next one");
    pinch(cx, handle, TouchPhase::Ended, 0.0);
}

#[gpui_kit::test]
fn a_tab_of_one_pane_is_left_in_peace_by_a_pinch(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[100]);
    gesture(cx, handle, &[0.15, 0.15, 0.15]);
    assert!(!zoomed(cx, &view), "a pane that is alone in its tab has all of it already");
}

#[gpui_kit::test]
fn with_the_gestures_off_no_pinch_is_heard_and_no_swipe_is_either_and_turned_on_again_the_same_pinch_zooms(cx: &mut TestAppContext) {
    use crate::config::SidebarSwipe;
    let (_guard, handle, view) = open(cx, &[100, 101]);
    let turn = |cx: &mut TestAppContext, on: bool| {
        view.update(cx, |ws, cx| {
            let mut config = ws.config.clone();
            config.trackpad_gestures = on;
            config.sidebar_swipe = SidebarSwipe::Always;
            ws.apply_config(&config, cx);
        });
        cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
    };
    turn(cx, false);
    gesture(cx, handle, &[0.15, 0.15, 0.15]);
    assert!(!zoomed(cx, &view), "the window has no ear for a pinch with the gestures off");
    assert_eq!(view.read_with(cx, |ws, _| ws.swipe_mode()), SidebarSwipe::Off, "and the swipe is off whatever the file says of it");
    turn(cx, true);
    assert_eq!(view.read_with(cx, |ws, _| ws.swipe_mode()), SidebarSwipe::Always, "turned on, the swipe is as the file says");
    gesture(cx, handle, &[0.15, 0.15, 0.15]);
    assert!(zoomed(cx, &view), "and the same pinch zooms");
}
