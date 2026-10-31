//! Tab in the one search (`build96`, t9; Tern 0.9.8): it takes the row that is lit and the list is gone, as Return does (the list used to step
//! down with Tab, which the arrows do). The terminal's own Tab is not touched: the palette is over the window and has the keyboard only while
//! it is open. Real keys through GPUI's input path with the app's own keys, in a window of three tabs.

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

/// A window of three tabs (`NAME 1`, `NAME 2`, `NAME 3`), the first in front, with the app's keys.
fn open(cx: &mut TestAppContext, name: &str) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    let name = name.to_string();
    let (guard, handle, view) = window(cx, |window, cx| {
        crate::app::bind_keys(cx);
        let mut ws = quiet_workspace(window, cx);
        for id in 1..=3_u32 {
            tab_of(&mut ws, &[id], &format!("{name} {id}"), window, cx);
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

/// The words are typed a letter at a time, as a hand does.
fn type_words(cx: &mut TestAppContext, handle: AnyWindowHandle, words: &str) {
    let keys: Vec<String> = words.chars().map(|letter| if letter == ' ' { "space".to_string() } else { letter.to_string() }).collect();
    press(cx, handle, &keys.join(" "));
}

fn front(cx: &mut TestAppContext, view: &Entity<Workspace>) -> usize {
    cx.update(|cx| view.read(cx).active)
}

fn list_is_open(cx: &mut TestAppContext, view: &Entity<Workspace>) -> bool {
    cx.update(|cx| view.read(cx).palette.is_some())
}

#[gpui_kit::test]
fn tab_takes_the_row_that_is_lit_and_the_list_is_gone_as_with_return(cx: &mut TestAppContext) {
    for key in ["enter", "tab"] {
        let (_guard, handle, view) = open(cx, "tab");
        press(cx, handle, "cmd-p");
        assert!(list_is_open(cx, &view), "the one search is open");
        type_words(cx, handle, "tab 2");
        press(cx, handle, key);
        assert_eq!(front(cx, &view), 1, "{key} took the row of `tab 2`, which was the first");
        assert!(!list_is_open(cx, &view), "and {key} closed the list");
    }
}

#[gpui_kit::test]
fn tab_with_nothing_found_does_nothing_and_the_list_stays_for_the_next_word(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, "tab");
    press(cx, handle, "cmd-p");
    type_words(cx, handle, "zzzqqq");
    press(cx, handle, "tab");
    assert!(list_is_open(cx, &view), "there was no row to take: the list is open");
    assert_eq!(front(cx, &view), 0);
}

#[gpui_kit::test]
fn the_arrows_step_the_list_and_tab_takes_the_row_they_lit_as_return_does(cx: &mut TestAppContext) {
    // The tabs are the only rows that a word of theirs finds, so the arrows walk over them; whichever tab the third row is, Tab and Return take the same.
    let mut taken = Vec::new();
    for key in ["enter", "tab"] {
        let (_guard, handle, view) = open(cx, "zeta");
        press(cx, handle, "cmd-p");
        type_words(cx, handle, "zeta");
        press(cx, handle, &format!("down down {key}"));
        assert!(!list_is_open(cx, &view), "{key} took a row, and the list is gone");
        taken.push(front(cx, &view));
    }
    assert_eq!(taken[0], taken[1], "Tab took the row that the arrows had lit, as Return does");
}

#[gpui_kit::test]
fn tab_in_a_pane_with_no_list_open_is_the_terminals_and_the_window_does_not_take_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, "tab");
    press(cx, handle, "tab");
    assert_eq!((front(cx, &view), list_is_open(cx, &view)), (0, false), "no list is open, so no row was taken and none was opened");
}
