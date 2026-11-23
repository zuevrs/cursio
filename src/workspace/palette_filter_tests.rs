//! The next filter of the palette, through the real keys (b3577): Command-] and Command-[ change the narrowing of the one search with the words kept, and with the palette
//! shut the same keys still go to the next pane and the one before it.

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

fn open(cx: &mut TestAppContext) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    let (guard, handle, view) = window(cx, move |window, cx| {
        crate::app::bind_keys(cx);
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1, 2], "tab", window, cx);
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

fn palette_says(cx: &mut TestAppContext, view: &Entity<Workspace>) -> String {
    cx.update(|cx| view.read(cx).palette.as_ref().map(|palette| palette.read(cx).describe(cx))).unwrap_or_else(|| "no palette".to_string())
}

#[gpui_kit::test]
fn command_bracket_walks_the_filters_with_the_words_kept(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx);
    press(cx, handle, "cmd-p b e l l");
    assert!(palette_says(cx, &view).starts_with("palette: everything, query \"bell\""), "{}", palette_says(cx, &view));
    press(cx, handle, "cmd-]");
    let said = palette_says(cx, &view);
    assert!(said.starts_with("palette: everything, query \">bell\"") && said.contains("narrowed: Commands"), "{said}");
    press(cx, handle, "cmd-]");
    let said = palette_says(cx, &view);
    assert!(said.contains("query \"@bell\"") && said.contains("narrowed: Agents and sessions"), "{said}");
    press(cx, handle, "cmd-[");
    press(cx, handle, "cmd-[");
    let said = palette_says(cx, &view);
    assert!(said.contains("query \"bell\"") && !said.contains("narrowed"), "back to the whole list with the same words: {said}");
    press(cx, handle, "cmd-[");
    let said = palette_says(cx, &view);
    assert!(said.contains("query \"!bell\"") && said.contains("narrowed: History"), "the one before the whole list is the history: {said}");
}

#[gpui_kit::test]
fn a_narrowing_with_no_chip_goes_to_the_whole_list_and_the_keys_are_the_panes_with_no_palette(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx);
    press(cx, handle, "cmd-p s e t space b e l l");
    assert!(palette_says(cx, &view).contains("narrowed: Settings"), "{}", palette_says(cx, &view));
    press(cx, handle, "cmd-]");
    let said = palette_says(cx, &view);
    assert!(said.contains("query \"bell\"") && !said.contains("narrowed"), "{said}");
    press(cx, handle, "escape");
    assert_eq!(palette_says(cx, &view), "no palette");
    // With no palette open the keys are what they always were: the next pane and the one before it.
    let focused = |cx: &mut TestAppContext| cx.update(|cx| view.read(cx).tabs[view.read(cx).active].focused);
    let first = focused(cx);
    press(cx, handle, "cmd-]");
    let second = focused(cx);
    assert_ne!(first, second, "Command-] with no palette goes to the next pane");
    press(cx, handle, "cmd-[");
    assert_eq!(focused(cx), first, "and Command-[ comes back");
}
