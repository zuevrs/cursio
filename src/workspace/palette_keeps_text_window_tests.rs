//! The palette that opens with what was typed in it last time (b3632, `palette_keeps_text`), through the real keys: off, it opens empty as it always did; on, the key that opens it brings
//! back the words that were in it when it was put away (by Escape or by a pick), selected so that the first letter typed replaces them. A key that opens it narrowed (a prefix) is asked
//! for that narrowing and takes nothing back, and what is kept is in the window's memory only.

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

fn open(cx: &mut TestAppContext, config: &str) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    let config = Config::parse(config).expect("a config");
    let (guard, handle, view) = window(cx, move |window, cx| {
        crate::app::bind_keys(cx);
        let mut ws = quiet_workspace(window, cx);
        ws.config = config;
        tab_of(&mut ws, &[1], "tab", window, cx);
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
fn off_the_palette_opens_empty_each_time(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, "");
    press(cx, handle, "cmd-p b e l l escape cmd-p");
    assert!(palette_says(cx, &view).starts_with("palette: everything, query \"\""), "{}", palette_says(cx, &view));
}

#[gpui_kit::test]
fn on_it_opens_with_the_last_words_selected_and_the_first_letter_replaces_them(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, "palette_keeps_text = true\n");
    press(cx, handle, "cmd-p");
    assert!(palette_says(cx, &view).starts_with("palette: everything, query \"\""), "nothing was typed yet: {}", palette_says(cx, &view));
    press(cx, handle, "b e l l escape cmd-p");
    assert!(palette_says(cx, &view).starts_with("palette: everything, query \"bell\""), "the words are back: {}", palette_says(cx, &view));
    // Selected: the first letter typed takes their place.
    press(cx, handle, "t a b");
    assert!(palette_says(cx, &view).starts_with("palette: everything, query \"tab\""), "{}", palette_says(cx, &view));
    // The words that stand when it is put away are what comes back, and a narrowing is part of them.
    press(cx, handle, "cmd-] escape cmd-p");
    assert!(palette_says(cx, &view).contains("query \">tab\""), "{}", palette_says(cx, &view));
}

#[gpui_kit::test]
fn a_key_that_opens_it_narrowed_takes_nothing_back_and_what_is_kept_is_the_last_text(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, "palette_keeps_text = true\n");
    press(cx, handle, "cmd-p b e l l escape");
    assert_eq!(cx.update(|cx| view.read(cx).goto.typed.clone()), "bell", "what was typed is kept in the window's memory");
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.open_narrowed(crate::palette::goto::Narrow::Tabs, window, cx))).expect("the window is open");
    settle(cx, handle);
    let said = palette_says(cx, &view);
    assert!(said.contains("query \"#\"") && said.contains("narrowed: Tabs"), "a key that asks for a narrowing gets it and no old words: {said}");
    press(cx, handle, "escape");
    assert_eq!(cx.update(|cx| view.read(cx).goto.typed.clone()), "#", "the last text is the narrowing that it was put away with");
}
