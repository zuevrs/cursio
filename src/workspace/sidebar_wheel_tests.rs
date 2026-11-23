//! The wheel over the list of the vertical tabs (`tabs_wheel`, b1850 B3), in a window of GPUI's test platform: with the setting on a scroll that goes up or down over the list walks
//! the tabs, one for each notch of a wheel and one for each stretch of a trackpad's travel, and the list does not scroll under it; with it off (as it is until the file says on)
//! nothing changes; and the places where the wheel must not listen are let through: a pane, a scroll with ⌘ held, a scroll that goes sideways. What is counted is pinned in
//! `sidebar::wheel_tests`; this pins what the window does with the count.

use super::door_tests::{quiet_workspace, tab_of};
use super::*;
use crate::config::TabsLayout;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, InputEvent as _, Modifiers, PlatformInput, ScrollDelta, ScrollEvent, ScrollSource, TestAppContext, TouchPhase};
use std::time::Duration;

type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// A window 1000 points wide with `tabs` tabs in the list at the left, the third of them in front, and the wheel as `wheel` says.
fn open(cx: &mut TestAppContext, tabs: u32, wheel: bool) -> Scene {
    let guard = crate::probe::lock_window();
    let options = gpui_kit::WindowOptions {
        window_bounds: Some(gpui_kit::WindowBounds::Windowed(gpui_kit::Bounds::new(
            gpui_kit::point(gpui_kit::px(0.0), gpui_kit::px(0.0)),
            gpui_kit::size(gpui_kit::px(1000.0), gpui_kit::px(700.0)),
        ))),
        ..Default::default()
    };
    let (handle, view) = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(options, cx, |window, cx| {
            cx.new(|cx| {
                let mut ws = quiet_workspace(window, cx);
                ws.config.tabs = TabsLayout::Vertical;
                ws.config.tabs_wheel = wheel;
                for n in 0..tabs {
                    tab_of(&mut ws, &[9600 + n], &format!("tab {n}"), window, cx);
                }
                ws.active = 2.min(tabs as usize - 1);
                ws
            })
        })
        .expect("a window")
    });
    let scene = (guard, handle, view);
    settle(cx, scene.1);
    scene
}

/// Time passes for what eases in, and the window is drawn twice so that the list knows where its rows are.
fn settle(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    let time = Duration::from_millis(600);
    cx.executor().advance_clock(time);
    crate::widgets::advance_clock(time);
    cx.run_until_parked();
    for _ in 0..2 {
        cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
    }
}

/// One scroll event at `at` points from the left edge, 300 down: `by` is what the content goes (across, then down), in points for a trackpad and in lines for a wheel.
fn scroll(cx: &mut TestAppContext, handle: AnyWindowHandle, phase: TouchPhase, by: (f32, f32), at: f32, precise: bool, modifiers: Modifiers) {
    cx.update_window(handle, |_, window, cx| {
        // The pointer is where the scroll is: the list under it is the one that would scroll.
        let there = gpui_kit::point(gpui_kit::px(at), gpui_kit::px(300.0));
        window.dispatch_event(gpui_kit::MouseMoveEvent { position: there, pressed_button: None, modifiers }.to_platform_input(), cx);
        let delta = if precise {
            ScrollDelta::Pixels(gpui_kit::point(gpui_kit::px(by.0), gpui_kit::px(by.1)))
        } else {
            ScrollDelta::Lines(gpui_kit::point(by.0, by.1))
        };
        window.dispatch_event(
            PlatformInput::Scroll(ScrollEvent { position: gpui_kit::point(gpui_kit::px(at), gpui_kit::px(300.0)), delta, modifiers, touch_phase: phase, source: ScrollSource::Pointer }),
            cx,
        );
        window.render_frame(cx);
    })
    .expect("the window is open");
}

/// A notch of a wheel at `at`: the content goes `lines` lines down (a negative number is the list scrolling down).
fn notch(cx: &mut TestAppContext, handle: AnyWindowHandle, lines: f32, at: f32) {
    scroll(cx, handle, TouchPhase::Moved, (0.0, lines), at, false, Modifiers::none());
}

/// The place of the tab in front, and where it stands in the order that the list draws the tabs.
fn front(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>) -> (usize, usize) {
    cx.update_window(handle, |_, window, cx| {
        let ws = view.read(cx);
        let order = ws.listed_tabs(window, cx).expect("the list is what shows the tabs");
        (ws.active, order.iter().position(|place| *place == ws.active).expect("the tab in front is listed"))
    })
    .expect("the window is open")
}

/// How far the list is scrolled down, in points.
fn scrolled(cx: &mut TestAppContext, view: &Entity<Workspace>) -> f32 {
    view.read_with(cx, |ws, _| -f32::from(ws.sidebar.scroll.offset().y))
}

const LIST: f32 = 60.0;
const PANE: f32 = 700.0;

#[gpui_kit::test]
fn the_setting_is_off_until_the_file_says_on_and_then_a_notch_walks_the_tabs_one_way_and_the_other(cx: &mut TestAppContext) {
    assert!(!crate::config::Config::default().tabs_wheel, "the wheel does not walk the tabs unless the file says so");
    let (_guard, handle, view) = open(cx, 5, true);
    let (_, at) = front(cx, handle, &view);
    assert_eq!(at, 2);
    // The content going up, a negative number, is the list going down: the next tab.
    notch(cx, handle, -1.0, LIST);
    assert_eq!(front(cx, handle, &view).1, 3);
    notch(cx, handle, -2.0, LIST);
    assert_eq!(front(cx, handle, &view).1, 4, "two notches in one event are two tabs, and the walk stops at the last one");
    notch(cx, handle, 1.0, LIST);
    assert_eq!(front(cx, handle, &view).1, 3, "a turn back walks at once: what was left over the end was not kept");
}

#[gpui_kit::test]
fn with_the_setting_off_a_notch_over_the_list_leaves_the_tab_in_front_and_scrolls_the_list_as_it_did(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, 40, false);
    let before = front(cx, handle, &view);
    notch(cx, handle, -3.0, LIST);
    assert_eq!(front(cx, handle, &view), before, "no tab is gone to");
    assert!(scrolled(cx, &view) > 0.0, "the list itself scrolled under the wheel, as it always did");
}

#[gpui_kit::test]
fn with_the_setting_on_the_list_does_not_scroll_under_the_wheel_that_walks_the_tabs(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, 40, true);
    view.update(cx, |ws, _| ws.active = 0);
    settle(cx, handle);
    assert_eq!(scrolled(cx, &view), 0.0);
    notch(cx, handle, -1.0, LIST);
    assert_eq!(front(cx, handle, &view).1, 1, "the next tab is in front");
    assert_eq!(scrolled(cx, &view), 0.0, "and the list stayed where it was: its second row is in view and nothing scrolled it");
}

#[gpui_kit::test]
fn a_scroll_over_a_pane_one_with_command_held_and_one_that_goes_sideways_walk_no_tab(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, 5, true);
    let before = front(cx, handle, &view);
    notch(cx, handle, -1.0, PANE);
    assert_eq!(front(cx, handle, &view), before, "over a pane the wheel is the pane's");
    scroll(cx, handle, TouchPhase::Moved, (0.0, -1.0), LIST, false, Modifiers { platform: true, ..Modifiers::none() });
    assert_eq!(front(cx, handle, &view), before, "a scroll with ⌘ held is not the wheel's");
    scroll(cx, handle, TouchPhase::Moved, (-5.0, -1.0), LIST, false, Modifiers::none());
    assert_eq!(front(cx, handle, &view), before, "a scroll that goes mostly sideways is the swipe's");
}

#[gpui_kit::test]
fn a_trackpad_walks_a_tab_for_each_stretch_of_its_travel_and_its_momentum_walks_none(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, 8, true);
    let none = Modifiers::none();
    scroll(cx, handle, TouchPhase::Started, (0.0, -25.0), LIST, true, none);
    assert_eq!(front(cx, handle, &view).1, 2, "a stretch is not yet there");
    scroll(cx, handle, TouchPhase::Moved, (0.0, -25.0), LIST, true, none);
    assert_eq!(front(cx, handle, &view).1, 3, "fifty points are a tab");
    scroll(cx, handle, TouchPhase::Moved, (0.0, -80.0), LIST, true, none);
    assert_eq!(front(cx, handle, &view).1, 5, "eighty more points, with ten over from before, are two more");
    scroll(cx, handle, TouchPhase::Ended, (0.0, 0.0), LIST, true, none);
    for _ in 0..6 {
        scroll(cx, handle, TouchPhase::Moved, (0.0, -80.0), LIST, true, none);
    }
    assert_eq!(front(cx, handle, &view).1, 5, "the system's momentum after the fingers lift goes through the list with no tab walked");
}
