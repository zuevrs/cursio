//! The commands that format the words of the field, and the paste of an address over selected words, while an input method has letters marked in it. Letters that are being made up are
//! not words of the draft yet: the library writes what it is given over them before it writes over the selection, so a mark, a list or a link that a command wrote would land on the letters
//! and the system would be holding letters that are no longer there. The key of a command is the command's all the same (it is not typed into the field either), nothing is written until
//! the letters are picked or let go of, and then the commands are what they were. What the commands write is `tests/prompt_marks_edits.rs`.

use super::format_keys::{field_with, select, words};
use super::*;
use crate::chat_ui::format_bar::Action;
use gpui_kit::component::input::Enter;
use std::ops::Range;

/// The input method marks `letters` where the caret is (or over what it marked before), and `chosen` of them (in UTF-16 units, as the system says) is the part that it has chosen; the field
/// has told the Thread of the step by the time this returns.
fn mark(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, letters: &str, chosen: Range<usize>) {
    cx.update_window(handle, |_, window, cx| {
        let composer = view.read(cx).composer.clone();
        composer.update(cx, |input, cx| input.replace_and_mark_text_in_range(None, letters, Some(chosen), window, cx));
    })
    .unwrap();
    cx.run_until_parked();
}

/// The word that was picked takes the place of what was marked, and is marked no more.
fn pick(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, word: &str) {
    cx.update_window(handle, |_, window, cx| {
        let composer = view.read(cx).composer.clone();
        composer.update(cx, |input, cx| input.replace_text_in_range(None, word, window, cx));
    })
    .unwrap();
    cx.run_until_parked();
}

/// The system lets go of the composition: what was marked stays in the field as the letters it is.
fn let_go(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) {
    cx.update_window(handle, |_, window, cx| {
        let composer = view.read(cx).composer.clone();
        composer.update(cx, |input, cx| input.unmark_text(window, cx));
    })
    .unwrap();
    cx.run_until_parked();
}

/// Whether the field holds letters that are marked.
fn is_marked(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) -> bool {
    cx.update_window(handle, |_, window, cx| {
        let composer = view.read(cx).composer.clone();
        composer.update(cx, |input, cx| input.marked_text_range(window, cx)).is_some()
    })
    .unwrap()
}

/// Every command of the bar and every key of a command is tried over the field as it is, and none of them writes anything.
fn nothing_writes(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, now: &str) {
    cx.update_window(handle, |_, window, cx| {
        for action in Action::ALL {
            let wrote = view.update(cx, |view, cx| view.format_field(action, window, cx));
            assert!(!wrote, "{action:?} writes nothing while letters are marked");
            assert_eq!(view.read(cx).draft(cx), now, "{action:?} leaves the field as it was");
        }
        for key in ["cmd-i", "cmd-u", "cmd-shift-x", "cmd-shift-7", "cmd-shift-8", "cmd-&", "cmd-*"] {
            window.press(key, cx);
            assert_eq!(view.read(cx).draft(cx), now, "{key} is not typed into the field either");
        }
    })
    .unwrap();
}

#[gpui_kit::test]
fn nothing_that_the_bar_or_a_key_does_writes_into_letters_that_an_input_method_has_marked(cx: &mut TestAppContext) {
    let (_guard, handle, view) = field_with(cx, "one  three", 4..4);
    mark(cx, handle, &view, "ni", 2..2);
    assert_eq!(words(&view, cx), "one ni three", "the letters are in the field");
    assert!(is_marked(cx, handle, &view), "and they are marked");
    nothing_writes(cx, handle, &view, "one ni three");
    assert!(is_marked(cx, handle, &view), "the letters are still marked: the input method is the one that finishes them");
}

#[gpui_kit::test]
fn a_clause_that_the_input_method_has_chosen_in_its_letters_is_no_selection_for_a_command_or_a_pasted_address(cx: &mut TestAppContext) {
    let (_guard, handle, view) = field_with(cx, "one  three", 4..4);
    mark(cx, handle, &view, "ni", 0..2);
    assert_eq!(words(&view, cx), "one ni three");
    cx.update_window(handle, |_, _, cx| {
        let field = view.read(cx).composer.read(cx);
        assert_eq!(&field.value().to_string()[field.selected_range()], "ni", "the clause is the selection of the field, as a person's selection is");
    })
    .unwrap();
    nothing_writes(cx, handle, &view, "one ni three");
    cx.update_window(handle, |_, window, cx| {
        cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string("https://example.com/a?b=1".to_string()));
        let linked = view.update(cx, |view, cx| view.paste_link(window, cx));
        assert!(!linked, "an address pasted over the clause is the field's own paste, and no link");
        assert_eq!(view.read(cx).draft(cx), "one ni three", "and the field is as it was");
    })
    .unwrap();
    assert!(is_marked(cx, handle, &view), "the letters are still marked");
}

#[gpui_kit::test]
fn the_key_that_begins_the_next_item_of_a_list_is_not_the_lists_while_letters_are_marked(cx: &mut TestAppContext) {
    let (_guard, handle, view) = field_with(cx, "- one", 5..5);
    mark(cx, handle, &view, "ni", 2..2);
    assert_eq!(words(&view, cx), "- oneni");
    let begins = |cx: &mut TestAppContext| {
        cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.list_on_enter(&Enter { secondary: false, shift: true }, window, cx))).unwrap()
    };
    assert!(!begins(cx), "no next item begins at letters that are being made up");
    assert_eq!(words(&view, cx), "- oneni", "and the field is as it was");
    assert!(is_marked(cx, handle, &view), "the letters are still marked");
    pick(cx, handle, &view, "ni");
    assert!(begins(cx), "once the letters are picked the key begins the next item");
    assert_eq!(words(&view, cx), "- oneni\n- ", "as it did before");
}

#[gpui_kit::test]
fn the_commands_are_what_they_were_once_the_letters_are_picked_or_let_go_of(cx: &mut TestAppContext) {
    let (_guard, handle, view) = field_with(cx, "one  three", 4..4);
    mark(cx, handle, &view, "ni", 2..2);
    pick(cx, handle, &view, "\u{4f60}");
    assert_eq!(words(&view, cx), "one \u{4f60} three");
    cx.update(|cx| select(&view, 4..7, cx));
    cx.update_window(handle, |_, window, cx| window.press("cmd-i", cx)).unwrap();
    assert_eq!(words(&view, cx), "one *\u{4f60}* three", "a picked word is a word of the draft: the key marks it");
    // Letters that the system let go of stay in the field as letters, and are as much the draft's.
    cx.update_window(handle, |_, window, cx| window.press("cmd-i", cx)).unwrap();
    assert_eq!(words(&view, cx), "one \u{4f60} three");
    cx.update(|cx| select(&view, 8..8, cx));
    mark(cx, handle, &view, "hao", 3..3);
    assert_eq!(words(&view, cx), "one \u{4f60} haothree");
    let_go(cx, handle, &view);
    assert!(!is_marked(cx, handle, &view));
    cx.update(|cx| select(&view, 8..11, cx));
    cx.update_window(handle, |_, window, cx| window.press("cmd-u", cx)).unwrap();
    assert_eq!(words(&view, cx), "one \u{4f60} <u>hao</u>three", "the letters that were let go of take a mark as any words do");
}
