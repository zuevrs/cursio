//! The key that opens the list of branches (Option-Command-.) and the row of the palette that does the same, in a folder that is no git repository (b3868). The Changes panel of such a folder says so and has no foot, and the
//! list is drawn in the foot, so a list that opened there would stand unseen with the keyboard in a field that is not drawn, and Escape would not be heard. The way in shows the panel, which says why there is no list,
//! and opens none; and a list that was opened before the window found out that the folder has no repository is put away, with the keyboard back in the pane. The key is the table's own, as the window of the test binds it
//! (a PC has none for it: `keymap::windows`, and its way in is the row of the palette, the same handler).

use super::branch_picker_key_tests::{Opened, open, picker, press};
use super::*;
use crate::palette::Command;
use crate::testkit::scratch::Scratch;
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

/// Whether the keyboard is in the pane that has it: what a key that is not the list's own, Escape among them, goes to.
fn keyboard_in_the_pane(cx: &mut TestAppContext, opened: &Opened) -> bool {
    let (_, handle, view) = opened;
    cx.update_window(*handle, |_, window, cx| {
        let ws = view.read(cx);
        let pane = ws.tabs[ws.active].focused;
        ws.panes[&pane].focus_handle(cx).is_focused(window)
    })
    .expect("the window is open")
}

/// The row of the palette that opens the list of branches, run.
fn open_the_list(cx: &mut TestAppContext, opened: &Opened) {
    let (_, handle, view) = opened;
    cx.update_window(*handle, |_, window, cx| view.update(cx, |ws, cx| ws.run_command(Command::OpenBranchPicker, window, cx))).expect("the window is open");
    settle(cx, *handle);
}

#[gpui_kit::test]
fn the_way_in_in_a_folder_that_is_no_repository_shows_the_panel_and_opens_no_list_and_the_keyboard_stays_where_escape_is_heard(cx: &mut TestAppContext) {
    // A folder with nothing in it and no repository (no `repository(..)`: that is what the other tests of the key make of theirs).
    let scratch = Scratch::new("branch-picker-nowhere");
    let root = scratch.create().to_path_buf();
    let opened = open(cx, Some(&root));
    assert!(keyboard_in_the_pane(cx, &opened), "the keyboard is in the pane to begin with");

    press(cx, opened.1, "alt-cmd-.");
    assert!(opened.2.read_with(cx, |ws, _| ws.files.open), "the panel is shown, and it says that the folder has no repository");
    assert_eq!(picker(cx, &opened), (false, false), "the list is not open: it would have no place to be drawn in");
    assert!(keyboard_in_the_pane(cx, &opened), "the keyboard did not go to a field that is not drawn: Escape is heard where it was");

    // And again by the row of the palette, and Escape after it: nothing was opened and nothing is left to put away.
    open_the_list(cx, &opened);
    assert_eq!(picker(cx, &opened), (false, false), "a second time opens no list either");
    press(cx, opened.1, "escape");
    assert_eq!(picker(cx, &opened), (false, false));
    assert!(keyboard_in_the_pane(cx, &opened), "Escape was heard by the pane");
}
