//! A line that waits for an answer has Esc wherever the keyboard is (`listen_for_escape`), but a sheet over the window stands over it in the order of the layers (`layers.rs`) and has the
//! first Esc, the line the second: the picture that a Thread shows large, the list of the notices that the mark of the bar opens, and a sheet of the shell, which the shell tells the window of
//! (`Workspace::set_update_covered`). Each is put
//! up the way the window puts it up; what is read is which of the two is still there after a key, never how either is drawn.

use super::scene_tests::{press, scene, settle};
use super::*;
use crate::chat_ui::ThreadPicture;
use crate::workspace::notice::Action;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::path::PathBuf;

/// The line that waits, put up as the window puts it up while a clone runs: it has a button and stays until it is answered.
fn ask_to_stop_a_clone(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>) {
    cx.update_window(handle, |_, window, cx| {
        workspace.update(cx, |ws, cx| ws.notice_asking("Cloning example", Action::CancelClone(crate::gitops::clone::Cancel::default()), window, cx))
    })
    .expect("the window is open");
    cx.run_until_parked();
}

/// Whether the line that waits is up.
fn waits(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> bool {
    cx.update(|cx| workspace.read(cx).notices.waits())
}

#[gpui_kit::test]
fn the_sheet_of_a_picture_has_the_first_escape_over_a_line_that_waits_and_the_line_has_the_second(cx: &mut TestAppContext) {
    let (_guard, handle, workspace, _) = scene(cx);
    ask_to_stop_a_clone(cx, handle, &workspace);
    // What a double click on a picture of a Thread does (the file is not there: the sheet is up all the same, with its note).
    cx.update_window(handle, |_, window, cx| {
        workspace.update(cx, |ws, cx| ws.open_viewer(ThreadPicture::file(PathBuf::from("/sheet-escape-test/none.png"), ""), window, cx))
    })
    .expect("the window is open");
    settle(cx, handle);
    let sheet_is_up = |cx: &mut TestAppContext| cx.update(|cx| workspace.read(cx).viewer.is_some());
    assert!(sheet_is_up(cx), "the sheet of the picture is not up");
    assert!(waits(cx, &workspace), "the line that waits went when the sheet opened");

    press(cx, handle, "escape");
    assert!(!sheet_is_up(cx), "the first Escape did not put the sheet away (the line under it took it: {})", !waits(cx, &workspace));
    assert!(waits(cx, &workspace), "the first Escape put away the line that is under the sheet");

    press(cx, handle, "escape");
    assert!(!waits(cx, &workspace), "the second Escape did not put the line away");
}

#[gpui_kit::test]
fn the_list_of_notices_has_the_first_escape_over_a_line_that_waits_and_the_line_has_the_second(cx: &mut TestAppContext) {
    let (_guard, handle, workspace, _) = scene(cx);
    ask_to_stop_a_clone(cx, handle, &workspace);
    // What the mark of the notices does: the list opens over the panes and has the keyboard.
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.toggle_notices(window, cx))).expect("the window is open");
    settle(cx, handle);
    let list_is_open = |cx: &mut TestAppContext| cx.update(|cx| workspace.read(cx).notices_list.open);
    assert!(list_is_open(cx), "the list of notices is not open");
    assert!(waits(cx, &workspace), "the line that waits went when the list opened");

    press(cx, handle, "escape");
    assert!(!list_is_open(cx), "the first Escape did not put the list away (the line under it took it: {})", !waits(cx, &workspace));
    assert!(waits(cx, &workspace), "the first Escape put away the line that is under the list");

    press(cx, handle, "escape");
    assert!(!waits(cx, &workspace), "the second Escape did not put the line away");
}

#[gpui_kit::test]
fn a_sheet_of_the_shell_keeps_the_escape_from_the_line_under_it_until_the_sheet_is_gone(cx: &mut TestAppContext) {
    let (_guard, handle, workspace, _) = scene(cx);
    ask_to_stop_a_clone(cx, handle, &workspace);
    // The shell says that one of its sheets (the first-run screen, the import, the Looks editor) is over the window: the key is the sheet's, which is not in this window to put itself away.
    cx.update(|cx| workspace.update(cx, |ws, cx| ws.set_update_covered(true, cx)));
    press(cx, handle, "escape");
    assert!(waits(cx, &workspace), "an Escape with a sheet of the shell over the window put away the line under the sheet");

    // The sheet is gone and the same key is the line's: the control that says the line does take the key when nothing stands over it.
    cx.update(|cx| workspace.update(cx, |ws, cx| ws.set_update_covered(false, cx)));
    press(cx, handle, "escape");
    assert!(!waits(cx, &workspace), "with nothing over the window the Escape is the line's");
}
