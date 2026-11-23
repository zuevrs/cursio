//! Return in a list of the field (b3280): the key that writes a line (Shift and Return, and Return where Command and Return is the key that sends) begins the next item of a bulleted or a
//! numbered list, keeping the indent and the quote marks of the line, and at an item that is empty it ends the list; the key that sends sends, and a line that is no list is the field's own.
//! The rule as pure edits of the text is `tests/prompt_lists_continue.rs`; Tab and Backspace in a list are the field's own, as the row recommended.

use super::format_keys::{field_with, press, say as say_in, undo, words};
use super::send_flip::{pressed, say};
use super::*;
use crate::config::{SendWhileWorking, SendWith};

/// An agent that is ready and has no turn at work.
fn idle() -> Vec<Event> {
    vec![
        Event::Hello { who: "Codex".into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) },
        Event::User { text: "earlier".into(), queued: false, files: Vec::new() },
        Event::Done { how: crate::chat::How::Fine, words: "done".into(), secs: 1 },
    ]
}

fn caret(view: &Entity<ChatView>, cx: &TestAppContext) -> usize {
    view.read_with(cx, |view, cx| view.composer.read(cx).cursor())
}

#[gpui_kit::test]
fn shift_return_at_the_end_of_an_item_begins_the_next_one_and_one_undo_takes_it_back(cx: &mut TestAppContext) {
    let (_guard, handle, view) = field_with(cx, "- one", 5..5);
    press(cx, handle, "shift-enter");
    assert_eq!(words(&view, cx), "- one\n- ", "the next item has its marker");
    assert_eq!(caret(&view, cx), 8, "and the caret is after it, where the words of the item go");
    undo(cx, handle);
    assert_eq!(words(&view, cx), "- one", "one undo takes the whole line back");
}

#[gpui_kit::test]
fn a_numbered_list_goes_on_with_the_next_number_and_ends_at_an_empty_item(cx: &mut TestAppContext) {
    let (_guard, handle, view) = field_with(cx, "1. one", 6..6);
    press(cx, handle, "shift-enter");
    assert_eq!(words(&view, cx), "1. one\n2. ");
    press(cx, handle, "shift-enter");
    assert_eq!(words(&view, cx), "1. one\n", "the item that has nothing in it ends the list");
    assert_eq!(caret(&view, cx), 7);
    // The line that was left is a line of words: the key writes a line as it always did.
    press(cx, handle, "shift-enter");
    assert_eq!(words(&view, cx), "1. one\n\n");
}

#[gpui_kit::test]
fn the_indent_and_the_quote_of_the_line_go_on_with_the_item(cx: &mut TestAppContext) {
    let (_guard, handle, view) = field_with(cx, "> - quoted", 10..10);
    press(cx, handle, "shift-enter");
    assert_eq!(words(&view, cx), "> - quoted\n> - ");
}

#[gpui_kit::test]
fn a_line_that_is_no_list_gets_the_fields_own_line(cx: &mut TestAppContext) {
    let (_guard, handle, view) = field_with(cx, "first", 5..5);
    press(cx, handle, "shift-enter");
    assert_eq!(words(&view, cx), "first\n");
    // Words that only look like a marker are no list.
    cx.update_window(handle, |_, window, cx| say_in(&view, "-5 degrees", 10..10, window, cx)).unwrap();
    press(cx, handle, "shift-enter");
    assert_eq!(words(&view, cx), "-5 degrees\n");
}

#[gpui_kit::test]
fn where_command_return_sends_return_writes_the_item_as_shift_return_does(cx: &mut TestAppContext) {
    let (_guard, handle, view) = field_with(cx, "- one", 5..5);
    cx.update(|cx| view.update(cx, |view, cx| view.set_send_keys(SendWith::CommandReturn, SendWhileWorking::Queue, cx)));
    press(cx, handle, "enter");
    assert_eq!(words(&view, cx), "- one\n- ");
}

#[gpui_kit::test]
fn where_return_sends_it_sends_the_message_as_it_is_and_no_item_is_begun(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, idle());
    assert_eq!(pressed(cx, handle, &view, "- one", &[], "enter"), vec![say("- one")]);
}
