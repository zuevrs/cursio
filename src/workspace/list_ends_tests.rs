//! The files that a search of the Files panel found are a list under the field. The field keeps Home, End and the caret; the list takes the chord of the start and the end of the text (Command and Up or Down, as a Mac has it)
//! for the first and the last file, and PageUp and PageDown for its pages (`controls::list_key`).

use super::list_letters_tests::{press, stand};
use super::*;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::fs;

/// A window whose folder has twelve files that all begin with `note`, with the keyboard in the search of the Files panel and `note` typed in it.
fn searched(cx: &mut TestAppContext) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>, PathBuf) {
    let names: Vec<String> = (1..=12).map(|n| format!("note{n:02}.txt")).collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let (guard, handle, view, dir) = stand(cx, "ends", &names, false);
    press(cx, handle, "cmd-alt-f");
    press(cx, handle, "cmd-shift-b");
    cx.update_window(handle, |_, window, cx| {
        window.input("note", cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    cx.executor().run_until_parked();
    (guard, handle, view, dir)
}

/// The file that is picked and how many were found.
fn picked(cx: &mut TestAppContext, view: &Entity<Workspace>) -> (usize, usize) {
    cx.update(|cx| (view.read(cx).files.pick, view.read(cx).files.found.len()))
}

#[gpui_kit::test]
fn the_chords_and_the_pages_go_to_the_ends_of_the_files_that_were_found_and_stop_there(cx: &mut TestAppContext) {
    let (_guard, handle, view, dir) = searched(cx);
    assert_eq!(picked(cx, &view), (0, 12), "the twelve files are found and the first is picked");
    press(cx, handle, "cmd-down");
    assert_eq!(picked(cx, &view), (11, 12), "Command and Down pick the last file");
    press(cx, handle, "cmd-up");
    assert_eq!(picked(cx, &view), (0, 12), "Command and Up the first");
    press(cx, handle, "pagedown");
    assert_eq!(picked(cx, &view), (10, 12), "a page is ten files");
    press(cx, handle, "pagedown");
    assert_eq!(picked(cx, &view), (11, 12), "and stops at the last");
    press(cx, handle, "pageup");
    assert_eq!(picked(cx, &view), (1, 12));
    press(cx, handle, "pageup");
    assert_eq!(picked(cx, &view), (0, 12), "and a page back stops at the first");
    let _ = fs::remove_dir_all(&dir);
}

#[gpui_kit::test]
fn the_field_still_moves_its_caret_and_the_chords_of_the_list_do_not_reach_it(cx: &mut TestAppContext) {
    let (_guard, handle, view, dir) = searched(cx);
    let at_end = |cx: &mut TestAppContext| {
        cx.update(|cx| view.read(cx).files.search.as_ref().map(|field| field.read(cx).caret_at_end(cx)).expect("the search has a field"))
    };
    assert!(at_end(cx), "the caret stands after what was typed");
    press(cx, handle, "left");
    assert!(!at_end(cx), "Left moves the caret: it is the field's");
    press(cx, handle, "cmd-down");
    assert_eq!(picked(cx, &view), (11, 12), "the chord went to the list");
    assert!(!at_end(cx), "and it did not move the caret to the end of the text, as the field would have");
    let _ = fs::remove_dir_all(&dir);
}
