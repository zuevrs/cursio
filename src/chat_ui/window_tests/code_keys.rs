//! The keys of the field with the caret in a block of code of the draft, read from the KEYS pressed through the window: Return writes a line that keeps the indentation and sends
//! nothing, Command and Return (Control and Return on a PC, the library's secondary key) sends the whole message as it is, Tab and Shift and Tab put the selected lines in and out, and
//! each of them is ONE step of undo. Outside a block of code the keys are what they were. No agent runs: what the window tells it is read from `said_so`. What the edits are as
//! plain data is `tests/prompt_code_keys.rs`.

use super::format_keys::{select, undo, words};
use super::send_flip::say as said;
use super::*;
use crate::config::{SendWhileWorking, SendWith};
use std::ops::Range;

/// An agent that is ready and has no turn at work.
fn idle() -> Vec<Event> {
    vec![
        Event::Hello { who: "Codex".into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) },
        Event::User { text: "earlier".into(), queued: false, files: Vec::new() },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ]
}

/// A window of the app's own keys with `text` in the field, `selected` of it selected and the keyboard in the field, drawn; the field has told of its words by the time this returns.
pub(super) fn code_window(cx: &mut TestAppContext, text: &str, selected: Range<usize>) -> (WindowGuard, AnyWindowHandle, Entity<ChatView>) {
    let (guard, handle, _terminal, view) = chat_window(cx, true, idle());
    cx.update(crate::app::bind_keys);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(700.0)));
        window.bounds_changed(cx);
        let field = view.read(cx).focus.clone();
        window.focus(&field, cx);
        view.update(cx, |view, cx| {
            view.composer.update(cx, |input, cx| {
                input.set_value(text, window, cx);
                input.set_selected_range(selected, cx);
            });
            view.empty = false;
        });
        let _ = frames_of(window, cx);
    })
    .unwrap();
    cx.run_until_parked();
    (guard, handle, view)
}

/// Other words in the field of the open window, `selected` of them selected, the keyboard in the field and the window drawn: one window serves a test for all its drafts.
pub(super) fn put(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, text: &str, selected: Range<usize>) {
    cx.update_window(handle, |_, window, cx| {
        let field = view.read(cx).focus.clone();
        window.focus(&field, cx);
        view.update(cx, |view, cx| {
            view.composer.update(cx, |input, cx| {
                input.set_value(text, window, cx);
                input.set_selected_range(selected, cx);
            });
            view.empty = false;
        });
        let _ = frames_of(window, cx);
    })
    .unwrap();
    cx.run_until_parked();
}

/// What the window told the agent after `keys` were pressed with the field as it stands.
pub(super) fn told_after(cx: &mut TestAppContext, handle: AnyWindowHandle, keys: &str) -> Vec<chat::Input> {
    forget_told();
    cx.update_window(handle, |_, window, cx| window.press(keys, cx)).unwrap();
    cx.run_until_parked();
    said_so()
}

/// Where the caret is, or what is selected, in the field now.
pub(super) fn selection(view: &Entity<ChatView>, cx: &TestAppContext) -> Range<usize> {
    view.read_with(cx, |view, cx| view.composer.read(cx).selected_range())
}

/// The words that are selected in the field now.
pub(super) fn chosen(view: &Entity<ChatView>, cx: &TestAppContext) -> String {
    view.read_with(cx, |view, cx| {
        let field = view.composer.read(cx);
        let text = field.value().to_string();
        text[field.selected_range()].to_string()
    })
}

/// The place after `needle` in `text`.
pub(super) fn after(text: &str, needle: &str) -> usize {
    text.find(needle).unwrap_or_else(|| panic!("{needle:?} is in {text:?}")) + needle.len()
}

#[gpui_kit::test]
fn return_in_a_block_of_code_writes_a_line_that_keeps_the_indentation_and_sends_nothing(cx: &mut TestAppContext) {
    let text = "```py\n    foo\n```";
    let caret = after(text, "foo");
    let (_guard, handle, view) = code_window(cx, text, caret..caret);
    let told = told_after(cx, handle, "enter");
    assert!(told.is_empty(), "Return sent nothing: {told:?}");
    assert_eq!(words(&view, cx), "```py\n    foo\n    \n```", "and wrote a line that begins as the one it was pressed in");
    let after_indent = "```py\n    foo\n    ".len();
    assert_eq!(selection(&view, cx), after_indent..after_indent, "with the caret after the indentation");
    undo(cx, handle);
    assert_eq!(words(&view, cx), text, "one undo takes the whole line back, indentation and all");
}

#[gpui_kit::test]
fn return_in_a_pasted_tilde_block_keeps_the_windows_break_and_explicit_send_keeps_every_byte(cx: &mut TestAppContext) {
    let text = "~~~rs\r\n  текст\r\n~~~";
    let caret = after(text, "текст");
    let (_guard, handle, view) = code_window(cx, text, caret..caret);
    assert!(told_after(cx, handle, "enter").is_empty());
    let edited = "~~~rs\r\n  текст\r\n  \r\n~~~";
    assert_eq!(words(&view, cx), edited);
    let at = caret + "\r\n  ".len();
    assert_eq!(selection(&view, cx), at..at);
    assert_eq!(told_after(cx, handle, "secondary-enter"), vec![said(edited)]);
}

#[gpui_kit::test]
fn shift_return_in_a_block_of_code_writes_the_same_line_and_a_selection_is_replaced_by_it(cx: &mut TestAppContext) {
    let text = "```sh\n\tcd /tmp && ls\n```";
    let (start, end) = (after(text, "cd "), after(text, "cd /tmp"));
    let (_guard, handle, view) = code_window(cx, text, start..end);
    let told = told_after(cx, handle, "shift-enter");
    assert!(told.is_empty(), "{told:?}");
    assert_eq!(words(&view, cx), "```sh\n\tcd \n\t && ls\n```", "the words that were selected are what the line replaced");
    undo(cx, handle);
    assert_eq!(words(&view, cx), text);
}

#[gpui_kit::test]
fn return_in_a_list_inside_a_block_of_code_is_a_line_of_the_code_and_no_next_item(cx: &mut TestAppContext) {
    let text = "```\n- item\n```";
    let caret = after(text, "item");
    let (_guard, handle, view) = code_window(cx, text, caret..caret);
    assert!(told_after(cx, handle, "enter").is_empty());
    assert_eq!(words(&view, cx), "```\n- item\n\n```");
}

#[gpui_kit::test]
fn command_return_in_a_block_of_code_sends_the_whole_message_exactly_as_it_is(cx: &mut TestAppContext) {
    // Spaces at the end of a line, tabs and a letter of each script: nothing of it is normalised on its way out.
    let text = "run:\n```sh\n\tfind . -name '*.rs'   \n    echo \"привет 🦀\"\n```";
    let caret = after(text, "'*.rs'");
    let (_guard, handle, view) = code_window(cx, text, caret..caret);
    let told = told_after(cx, handle, "secondary-enter");
    assert_eq!(told, vec![said(text)], "the key that sends sends all of the draft, byte for byte");
    assert_eq!(words(&view, cx), "", "and the field is empty again");
}

#[gpui_kit::test]
fn return_sends_as_it_always_did_where_the_caret_is_not_in_a_block_of_code(cx: &mut TestAppContext) {
    let text = "run it:\n```sh\nls\n```";
    // At the end of the line before the block, and after its closing fence.
    for caret in [after(text, "run it:"), text.len()] {
        let (_guard, handle, view) = code_window(cx, text, caret..caret);
        assert_eq!(told_after(cx, handle, "enter"), vec![said(text)], "caret at {caret}");
        assert_eq!(words(&view, cx), "");
    }
}

#[gpui_kit::test]
fn return_in_a_block_that_is_never_closed_is_a_line_and_the_closing_fence_gives_the_key_back(cx: &mut TestAppContext) {
    let text = "```sh\nls";
    let (_guard, handle, view) = code_window(cx, text, text.len()..text.len());
    assert!(told_after(cx, handle, "enter").is_empty(), "an open block holds its lines");
    assert_eq!(words(&view, cx), "```sh\nls\n");
    // The person closes it: the caret is after the fence, which is no code.
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| view.composer.update(cx, |input, cx| input.replace("```", window, cx)));
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(told_after(cx, handle, "enter"), vec![said("```sh\nls\n```")]);
}

#[gpui_kit::test]
fn where_command_return_sends_the_keys_of_a_block_of_code_are_the_same(cx: &mut TestAppContext) {
    let text = "```\n  a\n```";
    let caret = after(text, "a");
    let (_guard, handle, view) = code_window(cx, text, caret..caret);
    cx.update(|cx| view.update(cx, |view, cx| view.set_send_keys(SendWith::CommandReturn, SendWhileWorking::Queue, cx)));
    assert!(told_after(cx, handle, "enter").is_empty());
    assert_eq!(words(&view, cx), "```\n  a\n  \n```", "Return writes the line with the indentation, as it does where Return sends");
    assert_eq!(told_after(cx, handle, "secondary-enter"), vec![said("```\n  a\n  \n```")], "and Command and Return still sends");
}

#[gpui_kit::test]
fn the_tip_of_the_send_button_names_the_key_that_sends_while_the_caret_is_in_a_block_of_code(cx: &mut TestAppContext) {
    let text = "words\n```\ncode\n```";
    let (_guard, _handle, view) = code_window(cx, text, 3..3);
    let line = |cx: &TestAppContext| view.read_with(cx, |view, cx| view.send_describe(cx));
    assert_eq!(line(cx), None, "in the words Return sends and nothing is said");
    let inside = after(text, "code");
    cx.update(|cx| select(&view, inside..inside, cx));
    cx.run_until_parked();
    let said_in_code = line(cx).expect("in the code the keys have something to say");
    assert!(said_in_code.contains("New line") && said_in_code.contains("Command-Return Send"), "{said_in_code}");
    cx.update(|cx| select(&view, 3..3, cx));
    cx.run_until_parked();
    assert_eq!(line(cx), None, "and out of it they say nothing again");
}

#[gpui_kit::test]
fn tab_over_selected_lines_of_a_block_of_code_puts_them_in_and_shift_tab_takes_them_out(cx: &mut TestAppContext) {
    let text = "```\na\nb\n```";
    let (_guard, handle, view) = code_window(cx, text, 4..7);
    cx.update_window(handle, |_, window, cx| window.press("tab", cx)).unwrap();
    assert_eq!(words(&view, cx), "```\n    a\n    b\n```");
    assert_eq!(chosen(&view, cx), "    a\n    b", "the lines that were selected stay selected");
    cx.update_window(handle, |_, window, cx| {
        assert!(view.read(cx).focus.is_focused(window), "the keyboard stays in the field");
    })
    .unwrap();
    cx.update_window(handle, |_, window, cx| window.press("shift-tab", cx)).unwrap();
    assert_eq!(words(&view, cx), text, "the other key takes the step back");
    cx.update_window(handle, |_, window, cx| window.press("tab", cx)).unwrap();
    undo(cx, handle);
    assert_eq!(words(&view, cx), text, "one undo takes one Tab back");
}

#[gpui_kit::test]
fn tab_with_a_caret_in_a_block_of_code_writes_spaces_to_the_next_stop_and_nothing_outside_one(cx: &mut TestAppContext) {
    let text = "```\nab\n```";
    let caret = after(text, "ab");
    let (_guard, handle, view) = code_window(cx, text, caret..caret);
    cx.update_window(handle, |_, window, cx| window.press("tab", cx)).unwrap();
    assert_eq!(words(&view, cx), "```\nab  \n```", "to the next stop of four");
    assert_eq!(selection(&view, cx), caret + 2..caret + 2);
    // Words that are no code: Tab writes nothing into them.
    put(cx, handle, &view, "plain words", 0..5);
    cx.update_window(handle, |_, window, cx| window.press("tab", cx)).unwrap();
    assert_eq!(words(&view, cx), "plain words");
    // Nor into the fence that begins a block, nor into a selection that reaches one.
    put(cx, handle, &view, "```\na\n```", 4..9);
    cx.update_window(handle, |_, window, cx| window.press("tab", cx)).unwrap();
    assert_eq!(words(&view, cx), "```\na\n```");
}

#[gpui_kit::test]
fn shift_tab_with_nothing_to_take_out_goes_on_as_it_did(cx: &mut TestAppContext) {
    let text = "```\na\n```";
    let (_guard, handle, view) = code_window(cx, text, 4..5);
    cx.update_window(handle, |_, window, cx| window.press("shift-tab", cx)).unwrap();
    assert_eq!(words(&view, cx), text, "no line to take a step off: the words are as they were, and no Tab was written");
}

#[gpui_kit::test]
fn escape_lets_the_next_tab_walk_on_and_the_one_after_it_is_the_blocks_again(cx: &mut TestAppContext) {
    let text = "```\nab\n```";
    let caret = after(text, "ab");
    let (_guard, handle, view) = code_window(cx, text, caret..caret);
    cx.update_window(handle, |_, window, cx| window.press("escape", cx)).unwrap();
    cx.update_window(handle, |_, window, cx| window.press("tab", cx)).unwrap();
    assert_eq!(words(&view, cx), text, "the Tab that came after Escape wrote nothing into the block");
    // The keyboard is brought back to the caret: the next Tab is the block's.
    cx.update_window(handle, |_, window, cx| {
        let field = view.read(cx).focus.clone();
        window.focus(&field, cx);
        window.press("tab", cx)
    })
    .unwrap();
    assert_eq!(words(&view, cx), "```\nab  \n```", "and goes to the next stop");
}
