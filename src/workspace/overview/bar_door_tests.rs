//! The bar's door to the overview (build6_board_door, the owner's pictures of 2026-10-20): its glyph opens the Board, a press while it is open
//! puts it away, and the key of Show the Board does the same from either. A real window of GPUI's test platform with the bar drawn, and the clicks
//! go through the real input path by the name that the scripts know the glyph by (`bar-board`); two tabs, for the overview has nothing to show
//! with none.

use super::*;
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::popover_kit;
use gpui_kit::{AnyWindowHandle, Entity, TestAppContext};

type Opened = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

fn window_of_two(cx: &mut TestAppContext) -> Opened {
    popover_kit::window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[71], "one", window, cx);
        tab_of(&mut ws, &[72], "two", window, cx);
        ws
    })
}

/// Whether the Board is on the screen.
fn open(cx: &mut TestAppContext, (_, handle, workspace): &Opened) -> bool {
    handle.update(cx, |_, _, cx| workspace.read(cx).overview.is_some()).expect("the window is open")
}

/// The glyph of the bar, pressed as a hand presses it.
fn press_the_door(cx: &mut TestAppContext, (_, handle, _): &Opened) {
    popover_kit::click(cx, *handle, "bar-", "bar-board");
}

/// The key of Show the Board, as the window's handler for it takes it (the keymap of the app is not loaded in a test window).
fn show_all_tabs(cx: &mut TestAppContext, (_, handle, workspace): &Opened) {
    handle
        .update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.on_show_all_tabs(&ShowAllTabs, window, cx)))
        .expect("the window is open");
    popover_kit::spots(cx, *handle, "overview-");
}

#[gpui_kit::test]
fn the_bar_has_one_door_and_it_is_the_board_glyph_with_the_stack_icon_gone(cx: &mut TestAppContext) {
    let opened = window_of_two(cx);
    let names = popover_kit::drawn(cx, opened.1, "bar-");
    assert!(names.iter().any(|name| name == "bar-board"), "the glyph of the door is in the bar: {names:?}");
    assert!(!names.iter().any(|name| name == "bar-all-tabs"), "the stack icon is gone from the bar: {names:?}");
}

#[gpui_kit::test]
fn the_first_press_opens_the_board_and_the_second_puts_it_away(cx: &mut TestAppContext) {
    let opened = window_of_two(cx);
    assert!(!open(cx, &opened), "a window begins with the overview shut");
    press_the_door(cx, &opened);
    assert!(open(cx, &opened), "the first press opens the Board");
    press_the_door(cx, &opened);
    assert!(!open(cx, &opened), "the second press puts it away");
    press_the_door(cx, &opened);
    assert!(open(cx, &opened), "and it opens again");
}

#[gpui_kit::test]
fn the_key_of_show_the_board_opens_the_board_and_puts_it_away_as_the_door_does(cx: &mut TestAppContext) {
    let opened = window_of_two(cx);
    show_all_tabs(cx, &opened);
    assert!(open(cx, &opened), "the key opens the Board from a shut overview");
    show_all_tabs(cx, &opened);
    assert!(!open(cx, &opened), "the key again puts it away");
    // The door and the key are one switch: what one opened, the other puts away.
    press_the_door(cx, &opened);
    assert!(open(cx, &opened));
    show_all_tabs(cx, &opened);
    assert!(!open(cx, &opened), "the key puts away what the door opened");
    show_all_tabs(cx, &opened);
    press_the_door(cx, &opened);
    assert!(!open(cx, &opened), "and the door what the key opened");
    // What went with the stack icon is the button; the key and the palette line stay where they were.
    assert_eq!(Command::ShowAllTabs.shortcut(), Some("⇧⌘\\"));
    assert_eq!(Command::ShowAllTabs.title(), "Show the board");
}
