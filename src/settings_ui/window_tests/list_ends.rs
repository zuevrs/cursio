//! The lines that a search of the Settings found are a list under the field. The field keeps Home, End and the caret; the list takes the chord of the start and the end of the text (Command and Up or Down, as a Mac has
//! it) for its first and last line, and PageUp and PageDown for its pages (`controls::list_key`).

use super::rows_keyboard::tap;
use super::*;

/// A window with `word` typed in the search and the keyboard in the field.
fn searched(cx: &mut TestAppContext, word: &str) -> (WindowGuard, AnyWindowHandle, Entity<SettingsView>) {
    let (guard, handle, view) = settings_window(cx, Page::General, &Config::default());
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.search.update(cx, |field, cx| field.type_text(word, window, cx));
            view.focus_search(window, cx);
        })
    })
    .expect("the window is open");
    drawn(cx, handle);
    (guard, handle, view)
}

/// The line that the keyboard is on and how many lines were found.
fn lit(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> (usize, usize) {
    cx.update(|cx| (view.read(cx).cursor, view.read(cx).results_shown.len()))
}

#[gpui_kit::test]
fn the_chords_and_the_pages_go_to_the_ends_of_what_was_found_and_stop_there(cx: &mut TestAppContext) {
    let (_guard, handle, view) = searched(cx, "terminal");
    let (at, count) = lit(cx, &view);
    assert!(count >= 3, "a word that many rows have finds a list: {count}");
    assert_eq!(at, 0);
    tap(cx, handle, "cmd-down");
    assert_eq!(lit(cx, &view), (count - 1, count), "Command and Down light the last line");
    tap(cx, handle, "cmd-up");
    assert_eq!(lit(cx, &view), (0, count), "Command and Up the first");
    tap(cx, handle, "pagedown");
    assert_eq!(lit(cx, &view).0, 10.min(count - 1), "a page is ten lines and stops at the last");
    tap(cx, handle, "pageup");
    assert_eq!(lit(cx, &view).0, 0, "and a page back stops at the first");
}

#[gpui_kit::test]
fn the_field_still_moves_its_caret_and_the_chords_of_the_list_do_not_reach_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = searched(cx, "terminal");
    let at_end = |cx: &mut TestAppContext| cx.update(|cx| view.read(cx).search.read(cx).caret_at_end(cx));
    assert!(at_end(cx), "the caret stands after what was typed");
    tap(cx, handle, "left");
    assert!(!at_end(cx), "Left moves the caret: it is the field's");
    tap(cx, handle, "cmd-down");
    assert_eq!(lit(cx, &view).0, lit(cx, &view).1 - 1, "and the chord went to the list");
    assert!(!at_end(cx), "and it did not move the caret to the end of the text, as the field would have");
}

#[gpui_kit::test]
fn an_arrow_goes_round_at_the_ends_of_what_was_found(cx: &mut TestAppContext) {
    let (_guard, handle, view) = searched(cx, "terminal");
    let (_, count) = lit(cx, &view);
    assert!(count >= 3, "a word that many rows have finds a list: {count}");
    tap(cx, handle, "up");
    assert_eq!(lit(cx, &view).0, count - 1, "Up from the first line comes round to the last");
    tap(cx, handle, "down");
    assert_eq!(lit(cx, &view).0, 0, "and Down from the last comes round to the first");
    tap(cx, handle, "down");
    assert_eq!(lit(cx, &view).0, 1, "Down in the list goes one line on");
}
