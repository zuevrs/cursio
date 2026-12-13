//! Home, End and the page keys in the sheet of omp's settings: where the keyboard is on the list they light the first and the last row and go a page, stopping at the ends; the search
//! above the list keeps Home and End for its caret and gives the list the chord of the start and the end of its text (Command and Up or Down, as a Mac has it) and the page keys.
//! No omp is run: its `config` is a stand-in with two rows on the Model tab.

use super::omp_sheet_kit::*;
use super::*;
use crate::chat_ui::omp_settings::forget_tabs;

/// A key as a person presses it, and the frames after it.
fn press(cx: &mut TestAppContext, handle: AnyWindowHandle, keys: &str) {
    cx.update_window(handle, |_, window, cx| {
        window.press(keys, cx);
        window.render_frame(cx);
    })
    .unwrap();
    cx.run_until_parked();
}

/// The ids of the rows that the page lists, in the order that the sheet says them, and the one that the keys are on.
fn rows_and_cursor(said: &str) -> (Vec<String>, Option<String>) {
    let rows = said.lines().filter_map(|line| line.strip_prefix("omp row ")).filter_map(|rest| rest.split_once(':')).map(|(id, _)| id.to_string()).collect();
    let cursor = said.lines().find_map(|line| line.strip_prefix("omp cursor: ")).map(str::to_string);
    (rows, cursor)
}

/// The sheet is open over a Thread of omp, on its Model tab, and the keyboard is in it.
fn open(cx: &mut TestAppContext) -> (WindowGuard, AnyWindowHandle, Entity<ChatView>, Vec<String>) {
    forget_tabs();
    let (guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    cx.update(crate::app::bind_keys);
    as_omp(cx, handle, &terminal);
    open_sheet(cx, handle, &view, StandInOmp::new().runner());
    click(cx, handle, "omp-tab-model");
    let (rows, _) = rows_and_cursor(&report(cx, handle, &view));
    assert!(rows.len() >= 2, "the Model tab lists rows to walk: {rows:?}");
    (guard, handle, view, rows)
}

fn at(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) -> Option<String> {
    rows_and_cursor(&report(cx, handle, view)).1
}

#[gpui_kit::test]
fn home_and_end_light_the_first_and_the_last_setting_and_a_page_stops_at_the_ends(cx: &mut TestAppContext) {
    let (_guard, handle, view, rows) = open(cx);
    let (first, last) = (rows[0].clone(), rows[rows.len() - 1].clone());
    press(cx, handle, "down");
    assert_eq!(at(cx, handle, &view).as_deref(), Some(first.as_str()), "the first arrow takes the keyboard to the list, on its first row");
    press(cx, handle, "end");
    assert_eq!(at(cx, handle, &view).as_deref(), Some(last.as_str()), "End lights the last row");
    press(cx, handle, "home");
    assert_eq!(at(cx, handle, &view).as_deref(), Some(first.as_str()), "Home the first");
    press(cx, handle, "pagedown");
    assert_eq!(at(cx, handle, &view).as_deref(), Some(last.as_str()), "a page is longer than this list: it stops on the last row and does not come round");
    press(cx, handle, "pageup");
    assert_eq!(at(cx, handle, &view).as_deref(), Some(first.as_str()), "and a page back stops on the first");
}

#[gpui_kit::test]
fn the_chords_in_the_search_light_the_ends_of_the_list_and_take_the_keyboard_to_it(cx: &mut TestAppContext) {
    let (_guard, handle, view, rows) = open(cx);
    let (first, last) = (rows[0].clone(), rows[rows.len() - 1].clone());
    press(cx, handle, "down");
    press(cx, handle, "/");
    press(cx, handle, "cmd-down");
    assert_eq!(at(cx, handle, &view).as_deref(), Some(last.as_str()), "Command and Down in the search light the last row");
    // The keyboard is on the list now, where `/` goes back to the search.
    press(cx, handle, "/");
    press(cx, handle, "cmd-up");
    assert_eq!(at(cx, handle, &view).as_deref(), Some(first.as_str()), "Command and Up the first");
}

#[gpui_kit::test]
fn home_in_the_search_still_moves_its_caret(cx: &mut TestAppContext) {
    let (_guard, handle, view, _rows) = open(cx);
    press(cx, handle, "down");
    press(cx, handle, "/");
    cx.update_window(handle, |_, window, cx| {
        window.input("tim", cx);
        window.render_frame(cx);
    })
    .unwrap();
    press(cx, handle, "home");
    cx.update_window(handle, |_, window, cx| {
        window.input("x", cx);
        window.render_frame(cx);
    })
    .unwrap();
    let said = report(cx, handle, &view);
    assert!(said.contains("search \"xtim\""), "Home moved the caret to the start of the words and the list did not take it:\n{said}");
}
