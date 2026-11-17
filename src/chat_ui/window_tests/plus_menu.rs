//! The `+` of the field is a menu (the owner's A959, P3; Cursor's is): the same round button of 28 with its fill, and a press opens a small list of three rows over it, upward, as the
//! overflow's does: `Attach files` (the file prompt it always opened), `Mention a file` (an `@` where the words end, with the keyboard in the field, which opens the list of what can
//! be named) and `Commands` (a `/` as the first word, which opens the agent's commands; dimmed where words are written, for a `/` in the middle of them is a path).

use super::composer_axis::{drawn_in, his_thread};
use super::menus_and_slash::{drawn_again, slash_window};
use super::mentions_and_drafts::click_on;
use super::message_time::settle;
use super::*;

const ROWS: [&str; 3] = ["chat-attach-files", "chat-attach-mention", "chat-attach-commands"];

/// The list of the `+`, opened by a press on it, and what the window draws then.
fn open_the_list(window: &mut Window, cx: &mut App) -> std::collections::BTreeMap<String, (f32, f32, f32, f32)> {
    click_on(window, cx, "chat-attach");
    drawn_again(window, cx)
}

#[gpui_kit::test]
fn the_plus_is_still_the_round_button_of_28_and_a_press_opens_three_rows_upward_over_it(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = slash_window(cx, his_thread());
    cx.update_window(handle, |_, window, cx| {
        let rest = drawn_in(window, cx, 900.0);
        let plus = *rest.get("chat-attach").unwrap_or_else(|| panic!("the `+` is in the card: {:?}", names_with(&rest, "chat-")));
        assert!((plus.2 - slots::HEIGHT).abs() <= 0.5 && (plus.3 - slots::HEIGHT).abs() <= 0.5, "it is round, {} by {}: {plus:?}", plus.2, plus.3);
        assert!(ROWS.iter().all(|row| !rest.contains_key(*row)), "the list is shut at rest: {:?}", names_with(&rest, "chat-attach"));
        let open = open_the_list(window, cx);
        for row in ROWS {
            assert!(open.contains_key(row), "{row} is a row of the list: {:?}", names_with(&open, "chat-"));
        }
        let rows: Vec<(f32, f32, f32, f32)> = ROWS.iter().map(|row| open[*row]).collect();
        assert!(rows[0].1 < rows[1].1 && rows[1].1 < rows[2].1, "the rows are in the order of the words, from the top: {rows:?}");
        // It opens upward, over the button that opened it (the bar stands at the foot of the window).
        assert!(rows[2].1 + rows[2].3 <= plus.1 + 1.0, "the last row is over the button: {:?} {plus:?}", rows[2]);
        assert_eq!(open["chat-attach"], plus, "the button does not move or change its size when its list is open");
        window.press("escape", cx);
    })
    .unwrap();
}

/// A press on the `+` and then on one row of its list, each in an update of its own: what a press changes reaches the Thread, the list and the field when the update that made it is over.
fn press_row(cx: &mut TestAppContext, handle: AnyWindowHandle, row: &str) {
    cx.update_window(handle, |_, window, cx| click_on(window, cx, "chat-attach")).unwrap();
    settle(cx, handle);
    cx.update_window(handle, |_, window, cx| click_on(window, cx, row)).unwrap();
    settle(cx, handle);
}

/// The field has these words in it now (the Thread knows it when the update is over).
fn write(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, words: &str) {
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.composer.update(cx, |input, cx| input.set_value(words, window, cx)))).unwrap();
    settle(cx, handle);
}

#[gpui_kit::test]
fn mention_a_file_types_an_at_where_the_words_end_and_the_keyboard_is_in_the_field(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = slash_window(cx, his_thread());
    cx.update_window(handle, |_, window, cx| drawn_in(window, cx, 900.0)).unwrap();
    press_row(cx, handle, "chat-attach-mention");
    cx.update_window(handle, |_, window, cx| {
        assert_eq!(view.read(cx).draft(cx), "@", "an `@` in an empty field");
        assert!(gpui_kit::Focusable::focus_handle(&view.read(cx).composer, cx).is_focused(window), "and the keyboard is in the field, to write the first letters of a name");
    })
    .unwrap();
    // Where words are written the `@` begins a new word: after a space, since one in the middle of a word is no mention.
    write(cx, handle, &view, "fix the build");
    press_row(cx, handle, "chat-attach-mention");
    cx.update_window(handle, |_, _, cx| assert_eq!(view.read(cx).draft(cx), "fix the build @", "after what is written, with a space between")).unwrap();
}

#[gpui_kit::test]
fn commands_types_a_slash_as_the_first_word_and_does_nothing_where_words_are_written(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = slash_window(cx, his_thread());
    cx.update_window(handle, |_, window, cx| drawn_in(window, cx, 900.0)).unwrap();
    press_row(cx, handle, "chat-attach-commands");
    cx.update_window(handle, |_, _, cx| {
        assert_eq!(view.read(cx).draft(cx), "/", "a `/` in an empty field");
        assert!(view.read(cx).offers().is_some_and(|(rows, _)| !rows.is_empty()), "which opens the list of the agent's commands: {:?}", view.read(cx).offers());
    })
    .unwrap();
    // With words written a `/` would be a path in the middle of them: the row is dimmed and a press on it changes nothing.
    write(cx, handle, &view, "fix the build");
    press_row(cx, handle, "chat-attach-commands");
    cx.update_window(handle, |_, _, cx| assert_eq!(view.read(cx).draft(cx), "fix the build", "nothing was typed into words")).unwrap();
}

#[gpui_kit::test]
fn attach_files_asks_for_files_and_types_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = slash_window(cx, his_thread());
    cx.update_window(handle, |_, window, cx| drawn_in(window, cx, 900.0)).unwrap();
    press_row(cx, handle, "chat-attach-files");
    cx.update_window(handle, |_, window, cx| {
        let after = drawn_again(window, cx);
        assert_eq!(view.read(cx).draft(cx), "", "the row types nothing: it opens the prompt of files");
        assert!(ROWS.iter().all(|row| !after.contains_key(*row)), "and the list is shut after it: {:?}", names_with(&after, "chat-attach"));
    })
    .unwrap();
}
