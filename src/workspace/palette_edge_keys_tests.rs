//! Home and End in the one search (b1850, D5; b5083): they light the first and the last row of the list, as in every list of the window (`controls::walk`), with words typed in the field too
//! (they were the field's caret while words stood there, and a person who typed and wanted the last row had no key for it: the caret of a one-line field is moved by the arrows). PageDown and PageUp
//! go a page of the rows the card shows and stop at the ends (`controls::walk_page`). Real keys through GPUI's input path with the app's own keys, in a window of three tabs.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::window;
use super::*;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use crate::testkit::steps::{press_keys as press, settle};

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

// Mended to the new fact (b5083): with words typed Home and End go to the ends of the list, where they once moved the caret of the field and left the light where it was.
#[gpui_kit::test]
fn with_words_in_the_field_home_and_end_go_to_the_ends_of_the_list(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx);
    press(cx, handle, "cmd-p");
    press(cx, handle, "e d g e");
    let (_, count) = lit(cx, &view);
    assert!(count >= 3, "the three tabs are found: {count}");
    press(cx, handle, "down down");
    assert_eq!(lit(cx, &view).0, 2, "the light is on the third row");
    press(cx, handle, "end");
    assert_eq!(lit(cx, &view), (count - 1, count), "End with words typed lights the last row");
    press(cx, handle, "home");
    assert_eq!(lit(cx, &view), (0, count), "and Home the first");
}

/// What is typed in the one search.
fn palette_text(cx: &mut TestAppContext, view: &Entity<Workspace>) -> String {
    cx.update(|cx| view.read(cx).palette.as_ref().map(|palette| palette.read(cx).typed(cx)).expect("the one search is open"))
}

// The chord that a field has for the start and the end of its text is the list's under it (Command and Up or Down on a Mac, Control and Home or End on a PC: `controls::list_key`), so a person
// with words in the field has the ends of the list without Home and End, which are the list's here as well (above).
#[gpui_kit::test]
fn the_chords_of_the_start_and_the_end_of_the_text_light_the_ends_of_the_list(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx);
    press(cx, handle, "cmd-p");
    press(cx, handle, "e d g e");
    let (_, count) = lit(cx, &view);
    assert!(count >= 3, "the three tabs are found: {count}");
    press(cx, handle, "cmd-down");
    assert_eq!(lit(cx, &view), (count - 1, count), "Command and Down light the last row");
    press(cx, handle, "cmd-up");
    assert_eq!(lit(cx, &view), (0, count), "Command and Up light the first");
    assert_eq!(palette_text(cx, &view), "edge", "the words are as they were typed");
}

// The caret stays the field's: the arrows move it and the chords of the list do not.
#[gpui_kit::test]
fn the_field_still_moves_its_caret_and_the_chords_of_the_list_leave_it_where_it_is(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx);
    press(cx, handle, "cmd-p");
    press(cx, handle, "e d g e");
    press(cx, handle, "left cmd-down x");
    assert_eq!(palette_text(cx, &view), "edgxe", "Left moved the caret before the last letter, and Command and Down left it there");
}
