//! The overview is ONE form, the Board (the owner, 2026-11-09: «зачем мне grid? какую он пользу несет? учитывая что добираться до него в несколько
//! кликов»; the List and the Timeline went before the Grid). Its head has no choice of form, the key of Show the Board opens the Board and a second
//! press puts it away. A real window of GPUI's test platform with two tabs.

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

/// The key of Show the Board, as the window's handler for it takes it (the keymap of the app is not loaded in a test window), and one frame.
fn press_the_key(cx: &mut TestAppContext, (_, handle, workspace): &Opened) {
    handle
        .update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.on_show_all_tabs(&ShowAllTabs, window, cx)))
        .expect("the window is open");
    popover_kit::spots(cx, *handle, "overview-");
}

/// What the overview says of itself, for a script: none while it is shut.
fn said(cx: &mut TestAppContext, (_, _, workspace): &Opened) -> Option<String> {
    workspace.update(cx, |ws, cx| {
        ws.overview.as_ref()?;
        let mut out = String::new();
        ws.overview_describe(&mut out, cx);
        Some(out)
    })
}

#[gpui_kit::test]
fn the_key_opens_the_board_a_second_press_puts_it_away_and_the_head_has_no_choice_of_form(cx: &mut TestAppContext) {
    let opened = window_of_two(cx);
    assert_eq!(said(cx, &opened), None, "a window begins with the overview shut");
    press_the_key(cx, &opened);
    let lines = said(cx, &opened).expect("the key opened the overview");
    assert!(lines.contains("overview trays:"), "what the key opens is the Board, the one form that has trays: {lines}");
    let head = popover_kit::drawn(cx, opened.1, "overview-");
    for gone in ["overview-board", "overview-grid", "overview-list", "overview-timeline"] {
        assert!(!head.iter().any(|name| name == gone), "{gone}: the head has no choice of form: {head:?}");
    }
    press_the_key(cx, &opened);
    assert_eq!(said(cx, &opened), None, "the key again puts the overview away");
}
