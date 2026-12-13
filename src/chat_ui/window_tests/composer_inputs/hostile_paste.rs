//! What ⌘V puts in the field of a Thread when the words are not long enough to be a chip: a last line break is part of them and sends nothing, the paste into a Thread at work is a draft like any other (nothing is
//! said to the agent, nothing is queued), and hostile words are in the field as they are, a NUL, an escape and a lone return among them. What is long enough to be a chip is `paste_chip.rs`, and a file that was
//! copied is `paste_picture_file.rs`.

use super::*;
use crate::chat_ui::window_tests::format_keys::{field_with, say, undo, words};
use crate::testkit::{chords, hostile};

/// The keyboard is in the field, `text` is on the clipboard and the system's paste is pressed.
fn paste(window: &mut Window, cx: &mut App, view: &Entity<ChatView>, text: &str) {
    view.update(cx, |view, cx| window.focus(&view.focus, cx));
    cx.write_to_clipboard(ClipboardItem::new_string(text.to_string()));
    window.press(&chords::secondary("v"), cx);
}

/// The field is emptied without a word to anybody, as a draft that comes back or a message that is taken back does it.
fn empty_the_field(window: &mut Window, cx: &mut App, view: &Entity<ChatView>) {
    view.update(cx, |view, cx| view.composer.update(cx, |input, cx| input.set_value("", window, cx)));
}

#[gpui_kit::test]
fn a_paste_that_ends_with_a_line_break_is_words_in_the_field_and_sends_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    for text in ["hello\n", "hello\r\n", "hello\r", "line one\nline two\n", "x\n\n\n", "\n"] {
        forget_told();
        cx.update_window(handle, |_, window, cx| {
            empty_the_field(window, cx, &view);
            paste(window, cx, &view, text);
            let held = view.read(cx).draft(cx);
            assert!(held.trim() == text.trim(), "{text:?} came into the field as {held:?}");
            assert!(view.read(cx).files.is_empty(), "{text:?}: it is no chip");
        })
        .unwrap();
        assert!(said_so().is_empty(), "{text:?}: a paste sends nothing: {:?}", said_so());
    }
}

#[gpui_kit::test]
fn a_paste_into_a_thread_at_work_is_a_draft_and_nothing_is_said_or_queued(cx: &mut TestAppContext) {
    let said = vec![Event::User { text: "first".into(), queued: false, files: Vec::new() }, Event::Working { doing: Some("thinking".into()), secs: 0 }];
    let (_guard, handle, terminal, view) = chat_window(cx, true, said);
    forget_told();
    cx.update_window(handle, |_, window, cx| paste(window, cx, &view, "more words\nand a last line\n")).unwrap();
    cx.update(|cx| {
        assert_eq!(view.read(cx).draft(cx).trim_end(), "more words\nand a last line", "the words are in the field");
        let log = terminal.read(cx).chat().expect("a conversation");
        assert!(log.working.is_some(), "the turn is still at work");
        assert!(!log.items.iter().any(|item| matches!(item, Item::User { queued: true, .. })), "nothing waits for the agent that was not said");
    });
    assert!(said_so().is_empty(), "nothing is said to the agent: {:?}", said_so());
}

#[gpui_kit::test]
fn a_paste_of_hostile_words_is_the_words_in_the_field_as_they_are(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    for (name, text) in hostile::texts() {
        // The blank ones are no words to paste, and every other text of the corpus is under a thousand characters: words, and no chip.
        if text.trim().is_empty() {
            continue;
        }
        forget_told();
        cx.update_window(handle, |_, window, cx| {
            empty_the_field(window, cx, &view);
            paste(window, cx, &view, &text);
            let held = view.read(cx).draft(cx);
            assert!(held == text, "`{name}`: {} bytes were pasted and the field holds {}", text.len(), held.len());
            assert!(view.read(cx).files.is_empty(), "`{name}`: no chip");
        })
        .unwrap();
        assert!(said_so().is_empty(), "`{name}`: a paste sends nothing");
    }
}

#[gpui_kit::test]
fn one_step_of_undo_takes_a_paste_of_any_words_back_whole_and_leaves_what_stood_before_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = field_with(cx, "before ", 7..7);
    for (name, text) in hostile::texts() {
        if text.trim().is_empty() {
            continue;
        }
        cx.update_window(handle, |_, window, cx| {
            say(&view, "before ", 7..7, window, cx);
            paste(window, cx, &view, &text);
        })
        .unwrap();
        assert!(words(&view, cx) == format!("before {text}"), "`{name}`: the paste is in the field after what stood before it");
        undo(cx, handle);
        assert_eq!(words(&view, cx), "before ", "`{name}`: one step of undo takes the whole paste and nothing of what stood before it");
    }
}
