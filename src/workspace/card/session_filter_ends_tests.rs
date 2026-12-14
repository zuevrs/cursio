//! The ends and the pages of the past rows, asked of the filter that stands above them (`rows_key_from_filter`): the chord of the end of the text (Command and Down on a Mac) puts the keyboard in
//! the rows at the last of them, and the keys of the rows go on from there. The line keeps Home and End for its caret.

use super::past_rows_tests::{keyboard_in_the_pane, press, sessions_of, window_of};
use super::session_archive_tests::{ROOT, settle};
use super::*;
use crate::config::TabsLayout;
use crate::workspace::foot_filter_window_tests::{type_more, typed};
use gpui_kit::{AnyWindowHandle, Entity, TestAppContext};

/// A window of three tabs and sixty sessions, all listed, with the keyboard in the filter of the foot.
fn keyboard_in_the_filter(cx: &mut TestAppContext, tag: &str) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    let (guard, handle, view) = window_of(cx, TabsLayout::Vertical, true, 3, sessions_of(tag, 60));
    cx.update(|cx| {
        view.update(cx, |ws, cx| {
            // Mended to the right fact: the past rows of the list of tabs list the first three of a project until its `More (N)` is pressed, and `files.card.more` is the card of the
            // strip's batch, so with it the walk had four stops and an end at the fourth; the project's rows are opened as that press opens them.
            ws.sidebar.past_open.insert(PathBuf::from(ROOT));
            cx.notify();
        })
    });
    settle(cx, handle);
    keyboard_in_the_pane(cx, handle, &view);
    // As a press on the foot puts it there.
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.foot_focus(window, cx))).expect("the window is open");
    settle(cx, handle);
    (guard, handle, view)
}

#[gpui_kit::test]
fn the_chord_of_the_end_in_the_filter_goes_to_the_last_row_and_home_in_the_rows_comes_back_to_the_first(cx: &mut TestAppContext) {
    let (_guard, handle, view) = keyboard_in_the_filter(cx, "chord-ends");
    assert!(view.read_with(cx, |ws, _| ws.files.card.session_pick) == 0, "the walk begins at the first row");
    press(cx, handle, "cmd-down");
    let last = view.read_with(cx, |ws, _| ws.files.card.session_pick);
    assert!(last >= 59, "the chord is the end of the rows: {last}");
    assert!(!cx.update_window(handle, |_, window, cx| view.read(cx).foot_has_keys(window, cx)).expect("the window is open"), "and the keyboard is in the rows");
    press(cx, handle, "home");
    assert_eq!(view.read_with(cx, |ws, _| ws.files.card.session_pick), 0, "Home in the rows goes back to the first");
}

#[gpui_kit::test]
fn page_down_in_the_filter_goes_a_page_into_the_rows(cx: &mut TestAppContext) {
    let (_guard, handle, view) = keyboard_in_the_filter(cx, "chord-page");
    press(cx, handle, "pagedown");
    let at = view.read_with(cx, |ws, _| ws.files.card.session_pick);
    assert_eq!(at, controls::PAGE, "a page from the first row");
}

#[gpui_kit::test]
fn home_in_the_filter_still_moves_the_caret(cx: &mut TestAppContext) {
    let (_guard, handle, view) = keyboard_in_the_filter(cx, "chord-caret");
    type_more(cx, handle, "abc");
    press(cx, handle, "home");
    type_more(cx, handle, "x");
    assert_eq!(typed(cx, &view), "xabc", "the caret went to the start of the words, and the rows were not entered");
    assert_eq!(view.read_with(cx, |ws, _| ws.files.card.session_pick), 0);
}
