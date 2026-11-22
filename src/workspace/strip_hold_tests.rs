//! What the strip holds after a tab is closed by its x with the mouse (`strip_hold`): the tabs that are left keep their width, so the x of the next tab is where the pointer is and a row of tabs is
//! closed by pressing in one place, until the pointer goes out of the strip's row, a tab is added or another is picked, or the room changes; then the widths are the strip's own again (`tabs::fill_width`).
//! A window of the test platform with stand-in tabs, real presses and moves of the pointer, and the motion clock pinned so that it moves where a test moves it.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::{click_at, spots, window};
use super::strip_hold::Held;
use super::*;
use crate::config::TabsLayout;
use crate::tabs;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, InputEvent as _, MouseMoveEvent, TestAppContext, point};
use std::collections::BTreeMap;
use std::time::Duration;

// Numbers that no other test gives a pane.
const FIRST: PaneId = 9600;

type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>, crate::widgets::TestStepClockGuard);

/// A window 1500 points wide with six tabs along the top, the first in front, the strip stretching them (`tabs_fill`): six share the room at a width that four or five do not have, and they all fit at
/// the least, so that a close does not bring or take away the list of all tabs (which would change the room and end the hold, `a_room_that_changes_ends_the_hold`).
fn open(cx: &mut TestAppContext) -> Scene {
    let clock = crate::widgets::step_clock_in_test();
    let (guard, handle, view) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        for n in 0..6 {
            tab_of(&mut ws, &[FIRST + n], &format!("tab {n}"), window, cx);
        }
        ws.active = 0;
        ws.config.tabs = TabsLayout::Horizontal;
        ws.config.tabs_fill = true;
        ws
    });
    resize(cx, handle, 1500.0);
    (guard, handle, view, clock)
}

fn resize(cx: &mut TestAppContext, handle: AnyWindowHandle, width: f32) {
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(width), gpui_kit::px(700.0)));
        window.bounds_changed(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    settle(cx, handle);
}

/// Time passes past every glide of the window, and the frames that measure the strip and use what they measured are drawn.
fn settle(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    let time = Duration::from_millis(600);
    // What a close began (the timer that takes the picture of the closed tab away) starts its wait first. The motion clock goes on before the executor's, which runs the timers that fall due as
    // it goes: the timer finds the picture old enough to be taken away.
    cx.run_until_parked();
    crate::widgets::advance_clock(time);
    cx.executor().advance_clock(time);
    cx.run_until_parked();
    for _ in 0..3 {
        spots(cx, handle, "tab-strip");
    }
}

fn spot(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str) -> [f32; 4] {
    let all = spots(cx, handle, name);
    *all.get(name).unwrap_or_else(|| panic!("{name} is not drawn; what is: {:?}", all.keys().collect::<Vec<_>>()))
}

fn middle(spot: [f32; 4]) -> (f32, f32) {
    (spot[0] + spot[2] / 2.0, spot[1] + spot[3] / 2.0)
}

/// Whether two boxes stand in the same place: a probe writes a box in whole points, so a point is the same place.
fn same(a: [f32; 4], b: [f32; 4]) -> bool {
    a.iter().zip(b).all(|(a, b)| (a - b).abs() <= 1.0)
}

/// The width of each chip of the strip, by the place of its tab.
fn widths(cx: &mut TestAppContext, handle: AnyWindowHandle) -> BTreeMap<usize, f32> {
    spots(cx, handle, "tab-")
        .into_iter()
        .filter_map(|(name, [_, _, width, _])| Some((name.strip_prefix("tab-")?.parse().ok()?, width)))
        .collect()
}

/// The room that the strip has, as the bar measures it: the strip and what is free after the plus.
fn room(cx: &mut TestAppContext, handle: AnyWindowHandle) -> f32 {
    spot(cx, handle, "tab-strip")[2] + spot(cx, handle, "strip-free")[2]
}

/// The panes of the tabs, in the order of the row.
fn order(cx: &mut TestAppContext, view: &Entity<Workspace>) -> Vec<PaneId> {
    cx.update(|cx| view.read(cx).tabs.iter().map(|tab| tab.focused).collect())
}

fn held(cx: &mut TestAppContext, view: &Entity<Workspace>) -> Option<Held> {
    view.read_with(cx, |ws, _| ws.strip_hold.held())
}

/// The pointer goes to the place, no button down, and a frame is drawn there.
fn point_at(cx: &mut TestAppContext, handle: AnyWindowHandle, (x, y): (f32, f32)) {
    cx.update_window(handle, |_, window, cx| {
        let event = MouseMoveEvent { position: point(gpui_kit::px(x), gpui_kit::px(y)), pressed_button: None, modifiers: Default::default() };
        window.dispatch_event(event.to_platform_input(), cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    cx.run_until_parked();
}

/// A press on the x of the third tab with the pointer on it, and time for the tab to go: the strip holds the widths of the five that are left. Where the pointer is is returned.
fn close_the_third(cx: &mut TestAppContext, handle: AnyWindowHandle) -> (f32, f32) {
    let at = middle(spot(cx, handle, "tab-close-2"));
    point_at(cx, handle, at);
    click_at(cx, handle, at.0, at.1);
    settle(cx, handle);
    at
}

#[gpui_kit::test]
fn two_closes_in_a_row_by_the_mouse_leave_the_x_of_the_second_tab_where_the_pointer_is_and_the_widths_settle_at_its_exit(cx: &mut TestAppContext) {
    let (_guard, handle, view, _clock) = open(cx);
    let room = room(cx, handle);
    let six = tabs::fill_width(room, 6).unwrap_or_else(|| panic!("six tabs fit in {room} points: this window is too narrow for the test"));
    let four = tabs::fill_width(room, 4).expect("four tabs fit where six do");
    assert!(four > six + 20.0, "a share of four is wider than a share of six, or the test tells nothing: {four} and {six}");
    assert!(widths(cx, handle).values().all(|width| (width - six).abs() <= 0.6), "the six tabs share the room: {:?}", widths(cx, handle));
    let free = spot(cx, handle, "strip-free")[2];
    let first_x = spot(cx, handle, "tab-close-2");

    // The first press closes the third tab.
    let at = close_the_third(cx, handle);
    assert_eq!(order(cx, &view), [FIRST, FIRST + 1, FIRST + 3, FIRST + 4, FIRST + 5], "the x closed the third tab and no other");
    let second_x = spot(cx, handle, "tab-close-2");
    assert!(same(second_x, first_x), "the x of the tab that took the place of the closed one stands where the x of the closed one stood: {second_x:?} and {first_x:?}");
    assert!(widths(cx, handle).values().all(|width| (width - six).abs() <= 0.6), "the tabs keep their width: {:?} (six: {six})", widths(cx, handle));

    // The same press, with the pointer where it was, closes the next one.
    click_at(cx, handle, at.0, at.1);
    settle(cx, handle);
    assert_eq!(order(cx, &view), [FIRST, FIRST + 1, FIRST + 4, FIRST + 5], "the second press closed the tab that came to the pointer");
    let third_x = spot(cx, handle, "tab-close-2");
    assert!(same(third_x, first_x), "and the x of the tab after it stands where the pointer is again: {third_x:?} and {first_x:?}");
    assert!(widths(cx, handle).values().all(|width| (width - six).abs() <= 0.6), "the four tabs still have the width of six: {:?}", widths(cx, handle));
    let freed = spot(cx, handle, "strip-free")[2] - free;
    assert!((freed - 2.0 * (six + tabs::GAP)).abs() <= 1.5, "the two places that were closed are left as free room after the last tab: {freed} for two of {six}");
    assert!(held(cx, &view).is_some_and(|held| held.width == six), "the strip holds the width that the tabs had: {:?}", held(cx, &view));

    // The pointer goes out of the strip's row: the widths settle on what the strip gives four tabs.
    point_at(cx, handle, (at.0, 400.0));
    settle(cx, handle);
    assert_eq!(held(cx, &view), None, "the hold ends where the pointer leaves");
    assert!(widths(cx, handle).values().all(|width| (width - four).abs() <= 0.6), "the tabs share the room again: {:?} (four: {four})", widths(cx, handle));

    // Back in the strip nothing is held again.
    point_at(cx, handle, at);
    settle(cx, handle);
    assert!(widths(cx, handle).values().all(|width| (width - four).abs() <= 0.6), "the pointer coming back does not bring the hold back: {:?}", widths(cx, handle));
}

#[gpui_kit::test]
fn the_pointer_may_go_to_the_plus_and_the_free_room_of_the_row_and_the_hold_stays(cx: &mut TestAppContext) {
    let (_guard, handle, view, _clock) = open(cx);
    let room = room(cx, handle);
    let six = tabs::fill_width(room, 6).expect("six tabs fit");
    let at = close_the_third(cx, handle);
    assert!(held(cx, &view).is_some(), "a tab was closed by its x: the widths are held");
    for place in ["new-tab", "strip-free"] {
        let to = middle(spot(cx, handle, place));
        point_at(cx, handle, to);
        settle(cx, handle);
        assert!(held(cx, &view).is_some(), "the pointer is on {place}, which is in the row of the strip, and the widths are held");
        assert!(widths(cx, handle).values().all(|width| (width - six).abs() <= 0.6), "with the pointer on {place} the tabs have their width: {:?}", widths(cx, handle));
        point_at(cx, handle, at);
    }
    // Over the bar's own buttons at the right, and under the bar, the pointer is out of the row.
    point_at(cx, handle, (at.0, 400.0));
    assert_eq!(held(cx, &view), None, "the pointer is out of the row at last");
}

#[gpui_kit::test]
fn a_tab_that_is_closed_another_way_than_by_its_x_leaves_the_widths_to_the_strip(cx: &mut TestAppContext) {
    let (_guard, handle, view, _clock) = open(cx);
    let room = room(cx, handle);
    let five = tabs::fill_width(room, 5).expect("five tabs fit");
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.close_tab_at(2, window, cx))).expect("the window is open");
    settle(cx, handle);
    assert_eq!(held(cx, &view), None, "nothing is held after a tab is closed by a key or a menu");
    assert!(widths(cx, handle).values().all(|width| (width - five).abs() <= 0.6), "the five tabs share the room: {:?} (five: {five})", widths(cx, handle));
}

#[gpui_kit::test]
fn another_tab_in_front_ends_the_hold(cx: &mut TestAppContext) {
    let (_guard, handle, view, _clock) = open(cx);
    let room = room(cx, handle);
    let five = tabs::fill_width(room, 5).expect("five tabs fit");
    close_the_third(cx, handle);
    assert!(held(cx, &view).is_some(), "the widths are held");
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.select_tab_at(3, window, cx))).expect("the window is open");
    settle(cx, handle);
    assert_eq!(held(cx, &view), None, "a tab was picked another way: the hold is over");
    assert!(widths(cx, handle).values().all(|width| (width - five).abs() <= 0.6), "the tabs share the room again: {:?} (five: {five})", widths(cx, handle));
}

#[gpui_kit::test]
fn a_tab_that_is_added_ends_the_hold(cx: &mut TestAppContext) {
    let (_guard, handle, view, _clock) = open(cx);
    let room = room(cx, handle);
    let six = tabs::fill_width(room, 6).expect("six tabs fit");
    close_the_third(cx, handle);
    assert!(held(cx, &view).is_some(), "the widths are held");
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |ws, cx| {
            tab_of(ws, &[FIRST + 10], "tab 10", window, cx);
            cx.notify();
        })
    })
    .expect("the window is open");
    settle(cx, handle);
    assert_eq!(held(cx, &view), None, "a tab was added: the hold is over");
    assert!(widths(cx, handle).values().all(|width| (width - six).abs() <= 0.6), "six tabs share the room again: {:?} (six: {six})", widths(cx, handle));
}

#[gpui_kit::test]
fn a_room_that_changes_ends_the_hold(cx: &mut TestAppContext) {
    let (_guard, handle, view, _clock) = open(cx);
    close_the_third(cx, handle);
    assert!(held(cx, &view).is_some(), "the widths are held");
    resize(cx, handle, 1400.0);
    assert_eq!(held(cx, &view), None, "the window was made narrower: the hold is over");
    let room = room(cx, handle);
    let five = tabs::fill_width(room, 5).expect("five tabs fit in the narrower window");
    assert!(widths(cx, handle).values().all(|width| (width - five).abs() <= 0.6), "five tabs share the room that is: {:?} (five: {five})", widths(cx, handle));
}

#[test]
fn a_hold_stands_for_the_number_of_tabs_the_close_left_the_tab_in_front_and_the_room() {
    let held = Held { width: 126.0, tabs: 5, front: 7, room: 900.0 };
    assert!(held.stands(5, 7, 900.0));
    assert!(held.stands(5, 7, 900.5), "half a point of room is the same room");
    assert!(!held.stands(5, 7, 902.0), "two points of room are another room");
    assert!(!held.stands(6, 7, 900.0), "a tab was added");
    assert!(!held.stands(4, 7, 900.0), "a tab was closed another way");
    assert!(!held.stands(5, 8, 900.0), "another tab is in front");
}
