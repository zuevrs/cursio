//! A tab carried to either end of a strip that goes on scrolls it by itself (`tab_gap::pull_strip`): the offset moves by the speed that the pointer's nearness to the end asks for (`tabs::edge_pull`)
//! for the time that went by on the motion clock, one timer does it for the whole carry and it ends where the tab is let go, and the gap goes to the chip that the strip brings under the pointer.
//! A window of the test platform with forty stand-in tabs, the carry made by real presses and moves, and the motion clock pinned (`step_clock_in_test`) so that it moves where a test moves it.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::{spots, window};
use super::tab_gap::{PULL_EVERY, TIMERS};
use super::*;
use crate::config::TabsLayout;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, Bounds, InputEvent as _, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, TestAppContext, point};
use std::sync::atomic::Ordering;
use std::time::Duration;

// Numbers that no other test gives a pane.
const FIRST: PaneId = 9500;

type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>, crate::widgets::TestStepClockGuard);

/// A window 1000 points wide with forty tabs along the top: they do not fit, so the strip goes on at its end.
fn open(cx: &mut TestAppContext) -> Scene {
    let clock = crate::widgets::step_clock_in_test();
    let (guard, handle, view) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.config.tabs = TabsLayout::Horizontal;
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

/// Time passes past every glide of the window, and the frames that measure the strip and use what they measured are drawn.
fn settle(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    let time = Duration::from_millis(600);
    cx.executor().advance_clock(time);
    crate::widgets::advance_clock(time);
    cx.run_until_parked();
    for _ in 0..3 {
        spots(cx, handle, "tab-strip");
    }
}

/// Where the strip is, as the window holds it: the real points that the pointer is placed in.
fn strip(cx: &mut TestAppContext, view: &Entity<Workspace>) -> Bounds<Pixels> {
    view.read_with(cx, |ws, _| ws.tab_scroll.bounds())
}

/// Where the strip's ends are and the height of its middle.
fn ends(cx: &mut TestAppContext, view: &Entity<Workspace>) -> (f32, f32, f32) {
    let bounds = strip(cx, view);
    (f32::from(bounds.origin.x), f32::from(bounds.origin.x + bounds.size.width), f32::from(bounds.origin.y + bounds.size.height / 2.0))
}

/// How far the strip is scrolled from its start, and how far it can be.
fn scrolled(cx: &mut TestAppContext, view: &Entity<Workspace>) -> (f32, f32) {
    view.read_with(cx, |ws, _| (-f32::from(ws.tab_scroll.offset().x), f32::from(ws.tab_scroll.max_offset().x)))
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

/// The chips that are drawn, by the place of their tab: the left edge and the width of each.
fn chips(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Vec<(usize, f32, f32)> {
    spots(cx, handle, "tab-").into_iter().filter_map(|(name, [x, _, width, _])| Some((name.strip_prefix("tab-")?.parse().ok()?, x, width))).collect()
}

/// The tab at the start of what the strip shows is taken up and carried a few points: it is carried from then on, and the pointer is where the last glide left it.
fn take_up_the_first_tab_in_view(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>) {
    let (left, _, _) = ends(cx, view);
    let (_, x, width) = chips(cx, handle).into_iter().filter(|(_, x, _)| *x >= left - 0.5).min_by(|a, b| a.1.total_cmp(&b.1)).expect("a chip is in view");
    let y = ends(cx, view).2;
    let start = (x + width / 2.0, y);
    press(cx, handle, start);
    glide(cx, handle, (start.0 + 6.0, start.1));
    glide(cx, handle, (start.0 + 10.0, start.1));
}

/// The motion clock goes on by `motion` and the executor's by one beat of the timer of the carry, so the timer beats once, `motion` after it last did.
fn beat(cx: &mut TestAppContext, motion: Duration) {
    crate::widgets::advance_clock(motion);
    cx.executor().advance_clock(PULL_EVERY);
    cx.run_until_parked();
}

#[gpui_kit::test]
fn a_carried_tab_scrolls_the_strip_by_the_speed_that_its_nearness_to_an_end_asks_for_and_the_time_that_went_by(cx: &mut TestAppContext) {
    let (_guard, handle, view, _clock) = open(cx);
    let (left, right, y) = ends(cx, &view);
    let (at, most) = scrolled(cx, &view);
    assert_eq!((at, most > 600.0), (0.0, true), "forty tabs do not fit in 1000 points: the strip goes on to the right ({at}, {most})");
    take_up_the_first_tab_in_view(cx, handle, &view);
    let tenth = Duration::from_millis(100);

    // In the middle of the strip, outside both zones, the pointer asks nothing.
    glide(cx, handle, ((left + right) / 2.0, y));
    beat(cx, tenth);
    assert_eq!(scrolled(cx, &view).0, 0.0, "the strip stays where it is while the pointer is in the middle of it");

    // Ten points from the end: 480 (1 - 10 / 36) a second, for a tenth of a second.
    glide(cx, handle, (right - 10.0, y));
    beat(cx, tenth);
    let first = scrolled(cx, &view).0;
    assert!((first - 34.667).abs() < 0.05, "ten points from the end the strip went {first} in a tenth of a second, 34.667 is asked");

    // At the end itself the most, 480 a second: 48 more.
    glide(cx, handle, (right, y));
    beat(cx, tenth);
    let at_end = scrolled(cx, &view).0 - first;
    assert!((at_end - 48.0).abs() < 0.05, "at the end the strip went {at_end} in a tenth of a second, 48 is asked");

    // In the middle of the zone, 18 points from the end: 240 a second. What it moves by is the time that went by and not the number of beats: 0.3 seconds on two beats is 72.
    glide(cx, handle, (right - 18.0, y));
    let before = scrolled(cx, &view).0;
    beat(cx, tenth);
    beat(cx, tenth * 2);
    let middle = scrolled(cx, &view).0 - before;
    assert!((middle - 72.0).abs() < 0.1, "in the middle of the zone 0.3 seconds on two beats went {middle}, 72 is asked");

    // Outside the zone: one point beyond where it begins the pointer asks nothing.
    glide(cx, handle, (right - 37.0, y));
    let before = scrolled(cx, &view).0;
    beat(cx, tenth);
    assert_eq!(scrolled(cx, &view).0, before, "outside the zone the strip stays where it is");

    // The start of the strip: back, by the same numbers, 24 in a tenth of a second from the middle of its zone.
    glide(cx, handle, (left + 18.0, y));
    let before = scrolled(cx, &view).0;
    beat(cx, tenth);
    let back = before - scrolled(cx, &view).0;
    assert!((back - 24.0).abs() < 0.05, "in the middle of the zone at the start the strip went back {back} in a tenth of a second, 24 is asked");

    // Neither end is gone past.
    glide(cx, handle, (left, y));
    beat(cx, Duration::from_secs(10));
    assert_eq!(scrolled(cx, &view).0, 0.0, "the strip stops at its start");
    glide(cx, handle, (right, y));
    // Twenty seconds at 480 a second is more than the strip goes on for, and it is one beat: the offset is stopped at its end by the function that moves it.
    beat(cx, Duration::from_secs(20));
    let (at, most) = scrolled(cx, &view);
    assert!((at - most).abs() < 1.0, "and at its end: {at} of {most}");

    // A pointer that is not in the row of the strip asks nothing, however near the end its length is.
    glide(cx, handle, (left, y + 300.0));
    beat(cx, Duration::from_secs(10));
    assert!((scrolled(cx, &view).0 - at).abs() < 1.0, "a pointer far under the strip does not scroll it");
}

#[gpui_kit::test]
fn one_timer_does_it_for_the_whole_carry_and_it_ends_where_the_tab_is_let_go(cx: &mut TestAppContext) {
    let (_guard, handle, view, _clock) = open(cx);
    let (left, right, y) = ends(cx, &view);
    let tenth = Duration::from_millis(100);
    let began = TIMERS.load(Ordering::Relaxed);
    take_up_the_first_tab_in_view(cx, handle, &view);
    for x in [left + 200.0, left + 300.0, right - 20.0, right - 10.0, right - 5.0] {
        glide(cx, handle, (x, y));
    }
    beat(cx, tenth);
    glide(cx, handle, (right - 5.0, y));
    glide(cx, handle, (right - 6.0, y));
    beat(cx, tenth);
    assert_eq!(TIMERS.load(Ordering::Relaxed) - began, 1, "a carry has one timer, for all its moves");
    let carried = scrolled(cx, &view).0;
    assert!(carried > 0.0, "the pointer was in the zone: the strip went on ({carried})");

    // The tab is let go: nothing scrolls the strip any more, though the pointer is still where it was.
    release(cx, handle, (right - 6.0, y));
    assert!(view.read_with(cx, |ws, _| !ws.carries_tab()), "the tab is let go");
    let rest = scrolled(cx, &view).0;
    beat(cx, tenth);
    beat(cx, tenth);
    assert_eq!(scrolled(cx, &view).0, rest, "the strip stays where it is once the tab is let go");

    // The next carry has a timer of its own, and one only.
    take_up_the_first_tab_in_view(cx, handle, &view);
    glide(cx, handle, (right - 10.0, y));
    glide(cx, handle, (right - 12.0, y));
    beat(cx, tenth);
    assert_eq!(TIMERS.load(Ordering::Relaxed) - began, 2, "the next carry begins a timer, one");
    assert!(scrolled(cx, &view).0 > rest, "and the strip goes on again");
}

#[gpui_kit::test]
fn the_gap_goes_to_the_chip_that_the_strip_brings_under_the_pointer_while_the_pointer_rests(cx: &mut TestAppContext) {
    let (_guard, handle, view, _clock) = open(cx);
    let (_, right, y) = ends(cx, &view);
    let half_second = Duration::from_millis(500);
    take_up_the_first_tab_in_view(cx, handle, &view);
    let place = (right - 12.0, y);
    glide(cx, handle, place);
    let aimed = |cx: &mut TestAppContext| view.read_with(cx, |ws, _| ws.tab_gap.as_ref().map(|gap| gap.target)).expect("the gap is open while a tab is carried");
    // The strip goes on under a pointer that does not move. A beat scrolls it, and the next beat tells the chips of the pointer, as a move of it is told, before it scrolls it again: the chips
    // that hear of it are the ones of the frame that was drawn between the two, and the gap goes to the one that stands under the pointer in it.
    let mut told = 0;
    for _ in 0..10 {
        beat(cx, half_second);
        let under: Vec<usize> = chips(cx, handle).into_iter().filter(|(_, x, width)| *x <= place.0 && place.0 < x + width).map(|(ix, _, _)| ix).collect();
        let was = aimed(cx);
        // Over the gap itself, or between two chips, no chip holds the pointer and the gap stays; so does it where it is aimed at the chip already.
        if under.len() != 1 || under[0] == was {
            continue;
        }
        beat(cx, half_second);
        assert_eq!(aimed(cx), under[0], "the gap was aimed at chip {was} and the pointer was over chip {}: it goes there", under[0]);
        told += 1;
        if told == 2 {
            break;
        }
    }
    assert!(scrolled(cx, &view).0 > 300.0, "the strip went on past more chips than one");
    assert_eq!(told, 2, "the gap followed the chip under the pointer twice while the pointer rested");
}
