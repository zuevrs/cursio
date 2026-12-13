//! The keys that take letters out of the Thread's field and the keys that walk over them, put through the hostile texts (`testkit::hostile`: families of emoji, flags, key caps, a letter with five accents, a mark with
//! nothing before it, a right-to-left run, a line that ends with a lone return, a tab, an escape, a NUL). What a press takes or goes over is whole clusters, whatever it is made of: what is left is made of the
//! clusters that were there, the caret and the end of a selection stand at the edge of one, and a key that has something to take takes something, so that a key that is held ends. What is typed in is what the field
//! holds, and the words come back from a restart as they were (`draft_restore`).

use crate::chat_ui::window_tests::format_keys::{field_with, press, say, select, words};
use super::*;
use crate::graphemes::is_edge;
use crate::testkit::hostile;
use std::ops::Range;

/// The key that takes a word behind the caret and the one that takes a word in front of it: the Option key on a Mac and the Control key where the system has none.
const WORD_BACK: &str = if cfg!(target_os = "macos") { "alt-backspace" } else { "ctrl-backspace" };
const WORD_FORWARD: &str = if cfg!(target_os = "macos") { "alt-delete" } else { "ctrl-delete" };

/// The texts that the keys are tried with: the corpus, but for the long lines that only make a sweep of presses long (the long line of emoji stays, for its length).
fn texts() -> Vec<(&'static str, String)> {
    hostile::texts().into_iter().filter(|(name, text)| text.chars().count() <= 130 || *name == "emoji_long").collect()
}

/// `text` is the words of the field, with the caret at the end of it or at the start; what the field holds is what is given back, which is the text unless the field changed it.
fn put(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, text: &str, at_the_end: bool) -> String {
    cx.update_window(handle, |_, window, cx| say(view, text, 0..0, window, cx)).unwrap();
    let held = words(view, cx);
    let at = if at_the_end { held.len() } else { 0 };
    cx.update_window(handle, |_, _, cx| select(view, at..at, cx)).unwrap();
    held
}

/// What is selected in the field, as bytes of its words.
fn selection(view: &Entity<ChatView>, cx: &TestAppContext) -> Range<usize> {
    view.read_with(cx, |view, cx| view.composer.read(cx).selected_range())
}

#[gpui_kit::test]
fn the_keys_that_take_letters_behind_the_caret_leave_whole_clusters_of_what_was_there_and_always_take_something(cx: &mut TestAppContext) {
    let (_guard, handle, view) = field_with(cx, "", 0..0);
    for (name, text) in texts() {
        for key in ["backspace", "ctrl-h", WORD_BACK, "ctrl-w"] {
            let mut now = put(cx, handle, &view, &text, true);
            while !now.is_empty() {
                press(cx, handle, key);
                let left = words(&view, cx);
                assert!(left.len() < now.len(), "`{name}`: {key} took nothing of {now:?}");
                assert!(now.starts_with(&left) && is_edge(&now, left.len()), "`{name}`: {key} left {left:?} of {now:?}, which is not whole clusters of it");
                now = left;
            }
        }
    }
}

#[gpui_kit::test]
fn the_keys_that_take_letters_in_front_of_the_caret_leave_whole_clusters_of_what_was_there_and_always_take_something(cx: &mut TestAppContext) {
    let (_guard, handle, view) = field_with(cx, "", 0..0);
    for (name, text) in texts() {
        for key in ["delete", "ctrl-d", WORD_FORWARD] {
            let mut now = put(cx, handle, &view, &text, false);
            while !now.is_empty() {
                press(cx, handle, key);
                let left = words(&view, cx);
                assert!(left.len() < now.len(), "`{name}`: {key} took nothing of {now:?}");
                let at = now.len() - left.len();
                assert!(now.ends_with(&left) && is_edge(&now, at), "`{name}`: {key} left {left:?} of {now:?}, which is not whole clusters of it");
                now = left;
            }
        }
    }
}

#[gpui_kit::test]
fn the_arrows_walk_over_a_hostile_text_and_back_with_the_caret_and_the_selection_at_the_edge_of_a_cluster(cx: &mut TestAppContext) {
    let (_guard, handle, view) = field_with(cx, "", 0..0);
    for (name, text) in texts() {
        for (forward, back, shifted) in [("right", "left", false), ("shift-right", "shift-left", true)] {
            let held = put(cx, handle, &view, &text, false);
            let place = |cx: &TestAppContext| if shifted { selection(&view, cx).end } else { view.read_with(cx, |view, cx| view.composer.read(cx).cursor()) };
            let mut at = 0;
            while at < held.len() {
                press(cx, handle, forward);
                let now = place(cx);
                assert!(now > at, "`{name}`: {forward} did not move from {at} in {held:?}");
                assert!(is_edge(&held, now), "`{name}`: {forward} put the end at {now}, inside a cluster of {held:?}");
                at = now;
            }
            while at > 0 {
                press(cx, handle, back);
                let now = place(cx);
                assert!(now < at, "`{name}`: {back} did not move from {at} in {held:?}");
                assert!(is_edge(&held, now), "`{name}`: {back} put the end at {now}, inside a cluster of {held:?}");
                at = now;
            }
            assert_eq!(words(&view, cx), held, "`{name}`: no arrow changed the words");
        }
    }
}

#[gpui_kit::test]
fn what_is_typed_in_is_what_the_field_holds_and_what_a_restart_gives_back(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("hostile-typed");
    let (_guard, handle, view) = field_with(cx, "", 0..0);
    for (name, text) in texts() {
        put(cx, handle, &view, "", true);
        cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.type_text(&text, window, cx))).unwrap();
        let held = words(&view, cx);
        assert!(held == text, "`{name}`: {} bytes were typed in and the field holds {}", text.len(), held.len());
        // The next start: a field with nothing in it reads what was kept. Words that are only blanks are no draft.
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |view, cx| {
                view.composer.update(cx, |input, cx| input.set_value("", window, cx));
                view.draft_keys.clear();
                view.draft_edited = false;
                view.empty = true;
                view.draft_restore(window, cx);
            })
        })
        .unwrap();
        let back = words(&view, cx);
        let kept = if text.trim().is_empty() { "" } else { text.as_str() };
        assert!(back == kept, "`{name}`: {} bytes were kept and {} came back", kept.len(), back.len());
    }
}

/// The keys that take a word take a whole Russian word, and the space that leads to it goes with it, as they do for a word of Latin letters: the rule is Unicode's for words, and a letter with a mark of stress (the mark is a
/// part of its letter) is no word of its own.
#[gpui_kit::test]
fn the_keys_that_take_a_word_take_a_whole_russian_word_and_the_space_that_leads_to_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = field_with(cx, "", 0..0);
    // The words, whether the caret stands at their end (else at their start), the key, and what the field holds after one press and after the next.
    let table: [(&str, bool, &str, &str, &str); 5] = [
        ("привет мир", true, WORD_BACK, "привет ", ""),
        ("привет мир", true, "ctrl-w", "привет ", ""),
        ("привет мир", false, WORD_FORWARD, " мир", ""),
        ("приве\u{301}т мир", true, WORD_BACK, "приве\u{301}т ", ""),
        ("Достопримечательность в Москве", true, WORD_BACK, "Достопримечательность в ", "Достопримечательность "),
    ];
    for (text, at_the_end, key, once, twice) in table {
        assert_eq!(put(cx, handle, &view, text, at_the_end), text, "the field holds the words as they were given");
        press(cx, handle, key);
        assert_eq!(words(&view, cx), once, "{key} over {text:?}");
        press(cx, handle, key);
        assert_eq!(words(&view, cx), twice, "{key} again over {text:?}");
    }
}
