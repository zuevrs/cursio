//! A command that was typed (`!ls *.md`, `/review src/*.rs`) is run, or told to the agent, as it stands, so the bar over selected words, the keys of the marks and an address pasted over a
//! word write nothing into it: a star that a mark added would be another command. Words that only begin like one (`! ls`, a path, a message of several lines) are words, and have all of
//! these as they always had. What a command is, as plain data, is `shell_line::typed_command`.

use super::format_keys::{field_with, say, words};
use super::*;
use crate::chat_ui::format_bar::Action;
use crate::testkit::chords;
use std::ops::Range;

/// The second word of `text`: what a hand selects to put a mark on it.
fn second_word(text: &str) -> Range<usize> {
    let first = text.find(|c: char| !c.is_whitespace()).expect("a word");
    let after = first + text[first..].find(char::is_whitespace).expect("a second word");
    let start = after + text[after..].find(|c: char| !c.is_whitespace()).expect("a second word");
    start..text[start..].find(char::is_whitespace).map_or(text.len(), |at| start + at)
}

/// The names of the buttons of the bar that the window has drawn.
fn bar_names(window: &mut Window, cx: &mut App) -> Vec<String> {
    frames_of(window, cx).keys().filter(|name| name.starts_with("chat-format-")).cloned().collect()
}

#[gpui_kit::test]
fn no_bar_comes_over_a_command_that_was_typed_and_nothing_that_the_bar_or_a_key_does_writes_into_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = field_with(cx, "x", 0..0);
    for text in ["!grep -rn todo src/*.md", "!echo $(date) *.rs", "/review src/*.rs now", "/model fast", "  !ls -la ./build/*", "!find . -name '*.rs' -o -name '*.md'"] {
        cx.update_window(handle, |_, window, cx| {
            say(&view, text, second_word(text), window, cx);
            assert!(bar_names(window, cx).is_empty(), "{text:?}: no bar over a command: {:?}", bar_names(window, cx));
            for action in Action::ALL {
                let wrote = view.update(cx, |view, cx| view.format_field(action, window, cx));
                assert!(!wrote, "{text:?}: {action:?} writes nothing");
                assert_eq!(view.read(cx).draft(cx), text, "{text:?}: {action:?} leaves the command as it was typed");
            }
            for key in ["cmd-i", "cmd-u", "cmd-shift-x", "cmd-shift-7", "cmd-shift-8", "cmd-&", "cmd-*"] {
                window.press(key, cx);
                assert_eq!(view.read(cx).draft(cx), text, "{text:?}: {key}");
            }
        })
        .unwrap();
    }
}

#[gpui_kit::test]
fn words_that_only_begin_like_a_command_have_the_bar_and_the_keys_as_words_have(cx: &mut TestAppContext) {
    let (_guard, handle, view) = field_with(cx, "x", 0..0);
    for text in ["! see docs now", "wow! see docs now", "/usr/lib is gone: see docs now", "!ls\nsee docs now", "see docs now"] {
        let at = text.find("docs").unwrap();
        cx.update_window(handle, |_, window, cx| {
            say(&view, text, at..at + 4, window, cx);
            assert!(bar_names(window, cx).iter().any(|name| name == "chat-format-bold"), "{text:?}: the bar is over the words: {:?}", bar_names(window, cx));
            window.press("cmd-i", cx);
            assert_eq!(view.read(cx).draft(cx), format!("{}*docs*{}", &text[..at], &text[at + 4..]), "{text:?}: the key marks the words");
        })
        .unwrap();
    }
}

#[gpui_kit::test]
fn an_address_pasted_over_a_word_of_a_command_is_the_address_and_over_a_word_of_a_sentence_it_is_a_link(cx: &mut TestAppContext) {
    for (text, word, kept) in [
        ("!curl -sI HOST", "HOST", "!curl -sI https://example.com/a?b=1"),
        ("/review HOST", "HOST", "/review https://example.com/a?b=1"),
        ("see HOST now", "HOST", "see [HOST](https://example.com/a?b=1) now"),
    ] {
        let at = text.find(word).unwrap();
        let (_guard, handle, view) = field_with(cx, text, at..at + word.len());
        cx.update_window(handle, |_, window, cx| {
            cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string("https://example.com/a?b=1".to_string()));
            window.press(&chords::secondary("v"), cx);
        })
        .unwrap();
        assert_eq!(words(&view, cx), kept, "{text:?}");
    }
}
