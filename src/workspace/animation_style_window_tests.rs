//! The animation style in a window (`animation_style`: Snappy, Natural or Off): what it does to the line round the pane in front, to a split and a close, and to the list of tabs that comes or goes.
//! Snappy is how they always moved; Natural is a slower spring with a slight swing past the end; Off puts everything at its place at once. GPUI's test window on the motion clock that a test pins.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::{spots, window};
use super::*;
use crate::config::{AnimationStyle, FocusBorderAnimation, FocusBorderColor};
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::time::Duration;

type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// A tab of the panes `ids` in the style that `style` says, the line round the pane in front a glide, and the keyboard on the first pane.
fn open(cx: &mut TestAppContext, style: AnimationStyle, ids: &[PaneId]) -> Scene {
    let (guard, handle, view) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.config.animation_style = style;
        ws.config.focus_border_color = FocusBorderColor::Accent;
        ws.config.focus_border_animation = FocusBorderAnimation::Glide;
        tab_of(&mut ws, ids, "tab", window, cx);
        ws
    });
    go_to(cx, handle, &view, ids[0]);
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

/// The motion clock is pinned in a test: it moves only by this (and the executor's with it).
fn pass(cx: &mut TestAppContext, millis: u64) {
    let time = Duration::from_millis(millis);
    cx.executor().advance_clock(time);
    crate::widgets::advance_clock(time);
    cx.run_until_parked();
}

/// Where the left side of the line round the pane in front is drawn now.
fn line_x(cx: &mut TestAppContext, handle: AnyWindowHandle) -> f32 {
    let found = spots(cx, handle, "pane-focus-line");
    found.get("pane-focus-line").map(|at| at[0]).unwrap_or_else(|| panic!("a line is drawn: {found:?}"))
}

/// Where the line is before the keyboard goes to the second pane, in the frame after it did, `wait` milliseconds after that, and when the glide is over.
fn run(cx: &mut TestAppContext, style: AnimationStyle, wait: u64) -> (f32, f32, f32, f32) {
    let (_guard, handle, view) = open(cx, style, &[1, 2]);
    let first = line_x(cx, handle);
    go_to(cx, handle, &view, 2);
    // The frame in which the glide begins is drawn before time passes, as the keys of a person are.
    let begun = line_x(cx, handle);
    pass(cx, wait);
    let at = line_x(cx, handle);
    pass(cx, 1000);
    (first, begun, at, line_x(cx, handle))
}

#[gpui_kit::test]
fn with_the_style_off_the_line_is_at_the_new_pane_at_once_and_with_snappy_or_natural_it_glides_there(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (first, begun, _, end) = run(cx, AnimationStyle::Off, 0);
    assert!(end > first + 10.0, "the line is at another pane in the end: {first} to {end}");
    assert!((begun - end).abs() < 0.5, "Off: it is there on the frame after the key: {begun} against {end}");
    for style in [AnimationStyle::Snappy, AnimationStyle::Natural] {
        let (first, begun, at, end) = run(cx, style, 40);
        assert!((begun - first).abs() < 1.5, "{style:?}: the frame after the key still has it at the old pane: {begun} against {first}");
        assert!(at > first + 2.0 && at < end - 2.0, "{style:?}: 40 ms after the key it is on its way: {first} to {end}, at {at}");
    }
}

#[gpui_kit::test]
fn natural_is_slower_than_snappy_at_first_and_swings_a_hair_past_the_pane_where_snappy_stops_at_it(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (first, _, snappy, end) = run(cx, AnimationStyle::Snappy, 40);
    let (_, _, natural, natural_end) = run(cx, AnimationStyle::Natural, 40);
    assert!((end - natural_end).abs() < 0.5, "both end at the same pane: {end} and {natural_end}");
    assert!((natural - first) < (snappy - first), "Natural has gone less of the way in 40 ms: {} against {}", natural - first, snappy - first);
    let highest = |cx: &mut TestAppContext, style: AnimationStyle| {
        let (_guard, handle, view) = open(cx, style, &[1, 2]);
        go_to(cx, handle, &view, 2);
        line_x(cx, handle);
        let mut highest = f32::MIN;
        for _ in 0..80 {
            pass(cx, 10);
            highest = highest.max(line_x(cx, handle));
        }
        (highest, line_x(cx, handle))
    };
    let (past, rest) = highest(cx, AnimationStyle::Natural);
    assert!(past > rest + 0.5, "Natural goes past the pane by a little and comes back: {past} against {rest}");
    let (past, rest) = highest(cx, AnimationStyle::Snappy);
    assert!(past < rest + 0.5, "Snappy stops at the pane: {past} against {rest}");
}

/// The key, the menu and the palette all come to `Workspace::split`. The panes that it makes are not known to the test server, and are told so.
fn split(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>) -> PaneId {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |ws, cx| {
            ws.split(Axis::Columns, window, cx);
            let leaves = ws.tabs[ws.active].root.leaves();
            for &id in &leaves {
                ws.session.unregister(id);
            }
            ws.tabs[ws.active].focused
        })
    })
    .expect("the window is open")
}

#[gpui_kit::test]
fn with_the_style_off_a_split_and_a_close_put_every_pane_in_its_place_at_once_and_otherwise_they_move_in_boxes(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    for style in [AnimationStyle::Snappy, AnimationStyle::Natural, AnimationStyle::Off] {
        let (_guard, handle, view) = open(cx, style, &[101]);
        let new = split(cx, handle, &view);
        let begun = spots(cx, handle, "pane-motion-");
        assert_eq!(!begun.is_empty(), style != AnimationStyle::Off, "{style:?}: panes are in boxes on their way after a split exactly when the style moves: {begun:?}");
        pass(cx, 700);
        assert!(spots(cx, handle, "pane-motion-").is_empty(), "{style:?}: and after its time every pane is its card");
        cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.request_close_pane(new, false, window, cx))).expect("the window is open");
        let closing = spots(cx, handle, "pane-motion-");
        assert_eq!(!closing.is_empty(), style != AnimationStyle::Off, "{style:?}: and the neighbour grows into the room of a closed pane in a box exactly when the style moves: {closing:?}");
    }
}

#[gpui_kit::test]
fn the_list_of_tabs_that_goes_is_drawn_on_its_way_out_unless_the_style_is_off(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    for style in [AnimationStyle::Snappy, AnimationStyle::Natural, AnimationStyle::Off] {
        let (_guard, handle, view) = open(cx, style, &[1, 2]);
        // A frame is drawn, which gives the window the style that the file says.
        spots(cx, handle, "pane-focus-line");
        let leaving = cx
            .update_window(handle, |_, _, cx| {
                view.update(cx, |ws, cx| {
                    // The list is 260 points wide and then it goes, whatever the frames before it left as its width: the panes begin after it and then at the edge.
                    ws.follow_sidebar(260.0, 260.0, cx);
                    ws.follow_sidebar(0.0, 0.0, cx);
                    ws.sidebar_leaving().is_some()
                })
            })
            .expect("the window is open");
        assert_eq!(leaving, style != AnimationStyle::Off, "{style:?}: the list that goes is drawn on its way out exactly when the style moves");
    }
}
