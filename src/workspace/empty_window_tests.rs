//! The window with no tab (`empty_window.rs`, t4 of `build65_tabs_park_splits_dnd`): the last tab is closed and the window stays with one button;
//! the button, Cmd-T and the palette each open a tab again; the saved state of such a window has no tab, and the frames that are drawn on the
//! way (a window with nothing in front used to be a frame that was asked for only a moment before the app ended) do not panic.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::{click, drawn, window};
use super::*;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::time::Duration;

type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// A window with one tab of one pane (id 1), drawn once. The key map is the app's own.
fn open(cx: &mut TestAppContext) -> Scene {
    let (guard, handle, view) = window(cx, |window, cx| {
        crate::app::bind_keys(cx);
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1], "only", window, cx);
        ws.active = 0;
        ws
    });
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

/// The last tab is closed the way the window closes it, and the window is told that it is empty, as the shell tells it.
fn close_the_last_tab(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>) {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |ws, cx| {
            ws.close_tab_at(0, window, cx);
            ws.rest_empty(window, cx);
        })
    })
    .expect("the window is open");
    settle(cx, handle);
}

fn tabs(cx: &mut TestAppContext, view: &Entity<Workspace>) -> usize {
    cx.update(|cx| view.read(cx).tabs.len())
}

#[gpui_kit::test]
fn the_last_tab_closed_leaves_a_window_that_says_there_is_no_terminal_and_has_one_button(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx);
    assert!(drawn(cx, handle, "empty-").is_empty(), "a window with a tab has none of it");
    close_the_last_tab(cx, handle, &view);
    assert_eq!(tabs(cx, &view), 0);
    assert!(cx.update(|cx| view.read(cx).is_empty_window()));
    let seen = drawn(cx, handle, "empty-");
    assert!(seen.contains(&"empty-window".to_string()) && seen.contains(&"empty-new-tab".to_string()), "drawn: {seen:?}");
    // Several more frames, as a window that stays open draws them: nothing indexes a tab that is not there.
    for _ in 0..4 {
        settle(cx, handle);
    }
}

#[gpui_kit::test]
fn the_button_opens_a_tab_and_the_usual_window_is_back(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx);
    close_the_last_tab(cx, handle, &view);
    click(cx, handle, "empty-", "empty-new-tab");
    settle(cx, handle);
    assert_eq!(tabs(cx, &view), 1);
    assert!(drawn(cx, handle, "empty-").is_empty(), "with a tab in front the empty window is gone");
    assert!(drawn(cx, handle, "tab-").iter().any(|name| name == "tab-0"), "and the strip has the tab");
}

#[gpui_kit::test]
fn cmd_t_opens_a_tab_in_the_empty_window(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx);
    close_the_last_tab(cx, handle, &view);
    cx.simulate_keystrokes(handle, "cmd-t");
    settle(cx, handle);
    assert_eq!(tabs(cx, &view), 1, "the keyboard is on the window itself, and Cmd-T is heard there");
}

#[gpui_kit::test]
fn the_palette_opens_in_the_empty_window_and_its_new_tab_opens_one(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx);
    close_the_last_tab(cx, handle, &view);
    cx.simulate_keystrokes(handle, "cmd-shift-p");
    settle(cx, handle);
    assert!(cx.update(|cx| view.read(cx).palette.is_some()), "the key of the palette is heard in the empty window");
    cx.simulate_keystrokes(handle, "n e w space t a b");
    settle(cx, handle);
    cx.simulate_keystrokes(handle, "enter");
    settle(cx, handle);
    assert_eq!(tabs(cx, &view), 1, "the first row for `new tab` is the command");
}

#[gpui_kit::test]
fn the_saved_state_of_a_window_with_no_tab_has_no_tab(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx);
    close_the_last_tab(cx, handle, &view);
    let state = cx.update(|cx| view.read(cx).state(cx));
    assert!(state.tabs.is_empty(), "nothing is saved for a tab that is not open, so the next start makes a fresh shell (`restore`)");
    assert_eq!(state.active, 0);
}

#[test]
fn a_ripple_goes_out_from_the_ring_fades_as_it_goes_and_the_second_is_half_a_cycle_behind() {
    use super::empty_window::ripple;
    let (way, strength) = ripple(0.0, 0.0);
    assert_eq!((way, strength), (0.0, 0.5), "it starts at the ring, at half strength");
    let mut last = f32::MAX;
    for step in 0..100 {
        let (way, strength) = ripple(step as f32 / 100.0, 0.0);
        assert!((0.0..1.0).contains(&way));
        assert!(strength <= last + f32::EPSILON, "a ripple only fades while it goes out: {strength} after {last}");
        last = strength;
    }
    assert!(last < 0.001, "by the end there is nothing of it left to see: {last}");
    // The second ripple is half a cycle behind: where the first has gone half way, the second begins.
    assert_eq!(ripple(0.5, 0.5).0, 0.0);
    assert_eq!(ripple(0.0, 0.5).0, 0.5);
}
