//! A tab carried to the top or the foot of the list of the vertical tabs scrolls the list by itself (`sidebar_pull.rs`, b1850 D8), as one carried to either end of the strip does
//! (`strip_pull_tests.rs`): the offset moves by the speed that the pointer's nearness to the end asks for (`tabs::edge_pull`) for the time that went by on the motion clock, one timer does it for
//! the whole carry and it ends where the tab is let go. A window of the test platform with forty stand-in tabs in the list, the carry made by real presses and moves, and the motion clock pinned
//! (`step_clock_in_test`) so that it moves where a test moves it.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::{spots, window};
use super::sidebar_pull::LIST_TIMERS;
use super::tab_gap::PULL_EVERY;
use super::*;
use crate::config::TabsLayout;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, Bounds, InputEvent as _, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, TestAppContext, point};
use std::sync::atomic::Ordering;
use std::time::Duration;

// Numbers that no other test gives a pane.
const FIRST: PaneId = 9700;

type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>, crate::widgets::TestStepClockGuard);

/// A window 1000 by 700 points with forty tabs in the list at its left: they do not fit, so the list goes on below its foot.
fn open(cx: &mut TestAppContext) -> Scene {
    let clock = crate::widgets::step_clock_in_test();
    let (guard, handle, view) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.config.tabs = TabsLayout::Vertical;
        for n in 0..40 {
            tab_of(&mut ws, &[FIRST + n], &format!("tab {n}"), window, cx);
        }
        ws.active = 0;
        ws
    });
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(1000.0), gpui_kit::px(700.0)));
        window.bounds_changed(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    settle(cx, handle);
    (guard, handle, view, clock)
}

/// Time passes past every glide of the window, and the frames that measure the list and use what they measured are drawn.
fn settle(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    let time = Duration::from_millis(600);
    cx.executor().advance_clock(time);
    crate::widgets::advance_clock(time);
    cx.run_until_parked();
    for _ in 0..3 {
        spots(cx, handle, "side-list");
    }
}

/// Where the list is, as the window holds it: the real points that the pointer is placed in.
fn list(cx: &mut TestAppContext, view: &Entity<Workspace>) -> Bounds<Pixels> {
    view.read_with(cx, |ws, _| ws.sidebar.scroll.bounds())
}

/// Where the list's top and foot are, and the width of its middle.
fn ends(cx: &mut TestAppContext, view: &Entity<Workspace>) -> (f32, f32, f32) {
    let bounds = list(cx, view);
    (f32::from(bounds.origin.y), f32::from(bounds.origin.y + bounds.size.height), f32::from(bounds.origin.x + bounds.size.width / 2.0))
}

/// How far the list is scrolled from its top, and how far it can be.
fn scrolled(cx: &mut TestAppContext, view: &Entity<Workspace>) -> (f32, f32) {
    view.read_with(cx, |ws, _| (-f32::from(ws.sidebar.scroll.offset().y), f32::from(ws.sidebar.scroll.max_offset().y)))
}

fn press(cx: &mut TestAppContext, handle: AnyWindowHandle, (x, y): (f32, f32)) {
    cx.update_window(handle, |_, window, cx| {
        let event = MouseDownEvent { button: MouseButton::Left, position: point(gpui_kit::px(x), gpui_kit::px(y)), modifiers: Default::default(), click_count: 1, first_mouse: false };
        window.dispatch_event(event.to_platform_input(), cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
}

/// The pointer goes to the place with the button down, and a frame is drawn there.
fn glide(cx: &mut TestAppContext, handle: AnyWindowHandle, (x, y): (f32, f32)) {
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
    cx.run_until_parked();
}

/// The rows that are drawn, by the place of their tab: the top edge and the height of each.
fn rows(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Vec<(usize, f32, f32)> {
    spots(cx, handle, "side-tab-").into_iter().filter_map(|(name, [_, y, _, height])| Some((name.strip_prefix("side-tab-")?.parse().ok()?, y, height))).collect()
}

/// The tab at the top of what the list shows is taken up and carried a few points: it is carried from then on, and the pointer is where the last glide left it.
fn take_up_the_first_row_in_view(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>) {
    let (top, _, x) = ends(cx, view);
    let (_, y, height) = rows(cx, handle).into_iter().filter(|(_, y, _)| *y >= top - 0.5).min_by(|a, b| a.1.total_cmp(&b.1)).expect("a row is in view");
    let start = (x, y + height / 2.0);
    press(cx, handle, start);
    glide(cx, handle, (start.0, start.1 + 6.0));
    glide(cx, handle, (start.0, start.1 + 10.0));
}

/// The motion clock goes on by `motion` and the executor's by one beat of the timer of the carry, so the timer beats once, `motion` after it last did.
fn beat(cx: &mut TestAppContext, motion: Duration) {
    crate::widgets::advance_clock(motion);
    cx.executor().advance_clock(PULL_EVERY);
    cx.run_until_parked();
}

#[gpui_kit::test]
fn a_carried_tab_scrolls_the_list_by_the_speed_that_its_nearness_to_an_end_asks_for_and_the_time_that_went_by(cx: &mut TestAppContext) {
    let (_guard, handle, view, _clock) = open(cx);
    let (top, foot, x) = ends(cx, &view);
    let (at, most) = scrolled(cx, &view);
    assert_eq!((at, most > 300.0), (0.0, true), "forty tabs do not fit in 700 points: the list goes on below its foot ({at}, {most})");
    take_up_the_first_row_in_view(cx, handle, &view);
    let tenth = Duration::from_millis(100);

    // In the middle of the list, outside both zones, the pointer asks nothing.
    glide(cx, handle, (x, (top + foot) / 2.0));
    beat(cx, tenth);
    assert_eq!(scrolled(cx, &view).0, 0.0, "the list stays where it is while the pointer is in the middle of it");

    // Ten points from the foot: 480 (1 - 10 / 36) a second, for a tenth of a second.
    glide(cx, handle, (x, foot - 10.0));
    beat(cx, tenth);
    let first = scrolled(cx, &view).0;
    assert!((first - 34.667).abs() < 0.05, "ten points from the foot the list went {first} in a tenth of a second, 34.667 is asked");

    // At the foot itself the most, 480 a second: 48 more.
    glide(cx, handle, (x, foot));
    beat(cx, tenth);
    let at_foot = scrolled(cx, &view).0 - first;
    assert!((at_foot - 48.0).abs() < 0.05, "at the foot the list went {at_foot} in a tenth of a second, 48 is asked");

    // In the middle of the zone, 18 points from the foot: 240 a second. What it moves by is the time that went by and not the number of beats: 0.3 seconds on two beats is 72.
    glide(cx, handle, (x, foot - 18.0));
    let before = scrolled(cx, &view).0;
    beat(cx, tenth);
    beat(cx, tenth * 2);
    let middle = scrolled(cx, &view).0 - before;
    assert!((middle - 72.0).abs() < 0.1, "in the middle of the zone 0.3 seconds on two beats went {middle}, 72 is asked");

    // Outside the zone: one point beyond where it begins the pointer asks nothing.
    glide(cx, handle, (x, foot - 37.0));
    let before = scrolled(cx, &view).0;
    beat(cx, tenth);
    assert_eq!(scrolled(cx, &view).0, before, "outside the zone the list stays where it is");

    // The top of the list: back, by the same numbers, 24 in a tenth of a second from the middle of its zone.
    glide(cx, handle, (x, top + 18.0));
    let before = scrolled(cx, &view).0;
    beat(cx, tenth);
    let back = before - scrolled(cx, &view).0;
    assert!((back - 24.0).abs() < 0.05, "in the middle of the zone at the top the list went back {back} in a tenth of a second, 24 is asked");

    // Neither end is gone past.
    glide(cx, handle, (x, top));
    beat(cx, Duration::from_secs(10));
    assert_eq!(scrolled(cx, &view).0, 0.0, "the list stops at its top");
    glide(cx, handle, (x, foot));
    // Twenty seconds at 480 a second is more than the list goes on for, and it is one beat: the offset is stopped at its end by the function that moves it.
    beat(cx, Duration::from_secs(20));
    let (at, most) = scrolled(cx, &view);
    assert!((at - most).abs() < 1.0, "and at its foot: {at} of {most}");

    // A pointer that is not over the list's column asks nothing, however near the foot its height is: the panes are there.
    glide(cx, handle, (900.0, top));
    beat(cx, Duration::from_secs(10));
    assert!((scrolled(cx, &view).0 - at).abs() < 1.0, "a pointer over the panes does not scroll the list");
}

#[gpui_kit::test]
fn one_timer_does_it_for_the_whole_carry_and_it_ends_where_the_tab_is_let_go(cx: &mut TestAppContext) {
    let (_guard, handle, view, _clock) = open(cx);
    let (top, foot, x) = ends(cx, &view);
    let tenth = Duration::from_millis(100);
    let began = LIST_TIMERS.load(Ordering::Relaxed);
    take_up_the_first_row_in_view(cx, handle, &view);
    for y in [top + 200.0, top + 300.0, foot - 20.0, foot - 10.0, foot - 5.0] {
        glide(cx, handle, (x, y));
    }
    beat(cx, tenth);
    glide(cx, handle, (x, foot - 5.0));
    glide(cx, handle, (x, foot - 6.0));
    beat(cx, tenth);
    assert_eq!(LIST_TIMERS.load(Ordering::Relaxed) - began, 1, "a carry has one timer, for all its moves");
    let carried = scrolled(cx, &view).0;
    assert!(carried > 0.0, "the pointer was in the zone: the list went on ({carried})");

    // The tab is let go: nothing scrolls the list any more, though the pointer is still where it was.
    release(cx, handle, (x, foot - 6.0));
    assert!(view.read_with(cx, |ws, _| !ws.carries_tab()), "the tab is let go");
    let rest = scrolled(cx, &view).0;
    beat(cx, tenth);
    beat(cx, tenth);
    assert_eq!(scrolled(cx, &view).0, rest, "the list stays where it is once the tab is let go");

    // The next carry has a timer of its own, and one only.
    take_up_the_first_row_in_view(cx, handle, &view);
    glide(cx, handle, (x, foot - 10.0));
    glide(cx, handle, (x, foot - 12.0));
    beat(cx, tenth);
    assert_eq!(LIST_TIMERS.load(Ordering::Relaxed) - began, 2, "the next carry begins a timer, one");
    assert!(scrolled(cx, &view).0 > rest, "and the list goes on again");
}
