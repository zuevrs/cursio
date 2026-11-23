//! Home and End in the one search (b1850, D5): with nothing typed they light the first and the last row, as in every list of the window (`controls::walk`); with words in the field they are the field's
//! own (its caret), and the light stays where it was. PageDown and PageUp go a page of the rows the card shows and stop at the ends (`controls::walk_page`). Real keys through GPUI's input path with the
//! app's own keys, in a window of three tabs.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::window;
use super::*;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::time::Duration;

fn settle(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    let time = Duration::from_millis(600);
    cx.executor().advance_clock(time);
    crate::widgets::advance_clock(time);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
}

/// A window of three tabs, the first in front, with the app's keys.
fn open(cx: &mut TestAppContext) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    let (guard, handle, view) = window(cx, |window, cx| {
        crate::app::bind_keys(cx);
        let mut ws = quiet_workspace(window, cx);
        for id in 1..=3_u32 {
            tab_of(&mut ws, &[id], &format!("edge {id}"), window, cx);
        }
        ws.active = 0;
        ws
    });
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.focus_current(window, cx))).expect("the window is open");
    settle(cx, handle);
    (guard, handle, view)
}

fn press(cx: &mut TestAppContext, handle: AnyWindowHandle, keys: &str) {
    cx.simulate_keystrokes(handle, keys);
    settle(cx, handle);
}

/// The row that is lit and how many rows are listed.
fn lit(cx: &mut TestAppContext, view: &Entity<Workspace>) -> (usize, usize) {
    cx.update(|cx| view.read(cx).palette.as_ref().map(|palette| palette.read(cx).lit_of()).expect("the one search is open"))
}

#[gpui_kit::test]
fn home_and_end_light_the_first_and_the_last_row_while_nothing_is_typed(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx);
    press(cx, handle, "cmd-p");
    let (at, count) = lit(cx, &view);
    assert!(count > 12, "the one search lists more than a page of rows with nothing typed: {count}");
    assert_eq!(at, 0, "the first row is lit");
    press(cx, handle, "end");
    assert_eq!(lit(cx, &view), (count - 1, count), "End lights the last row");
    press(cx, handle, "home");
    assert_eq!(lit(cx, &view), (0, count), "Home lights the first");
    press(cx, handle, "pagedown");
    let page = lit(cx, &view).0;
    assert!(page > 1 && page < count - 1, "a page is the rows that the card shows, more than one and fewer than all of them: {page} of {count}");
    press(cx, handle, "end pagedown");
    assert_eq!(lit(cx, &view).0, count - 1, "a page past the last row stays on it: it does not come round");
    press(cx, handle, "home pageup");
    assert_eq!(lit(cx, &view).0, 0, "and a page before the first stays on it");
}

#[gpui_kit::test]
fn with_words_in_the_field_home_and_end_are_the_fields_and_the_light_stays(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx);
    press(cx, handle, "cmd-p");
    press(cx, handle, "e d g e");
    let (_, count) = lit(cx, &view);
    assert!(count >= 3, "the three tabs are found: {count}");
    press(cx, handle, "down down");
    assert_eq!(lit(cx, &view).0, 2, "the light is on the third row");
    press(cx, handle, "end");
    assert_eq!(lit(cx, &view).0, 2, "End with words typed is the caret's: the light stays");
    press(cx, handle, "home");
    assert_eq!(lit(cx, &view).0, 2, "so is Home");
}
