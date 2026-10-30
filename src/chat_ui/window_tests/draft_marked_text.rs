//! Text that an input method has marked in the Thread's draft (b470). Tern mended this class three times (0.9.6: "Agent chats no longer drop CJK
//! input-method characters" and "input-method text shows on the caret's line"; 0.9.8: "also while resizing"). The terminal has an input handler of its
//! own (`src/view.rs`); the Thread's draft takes the kit's (`InputState`), and nothing here called it. What each test reads is what the field holds
//! (`value`), where the caret is (line and character) and whether the text is still marked, after each step of a composition: the letters that are
//! marked as they are typed, the word that takes their place, a dead key's accent that the next letter completes, and a window that is resized in the
//! middle of it. A draft with marked text in it is sent whole.

use super::*;
use crate::chat::{Event, Input};
use std::ops::Range;

const WHO: &str = "Claude Code";

/// A Thread that is up and ready, so that what is written can be sent.
fn up() -> Vec<Event> {
    vec![Event::Reset, Event::Hello { who: WHO.into(), cwd: "/w".into(), ready: true, session: Some("s-1".into()) }]
}

/// What the window told the agent, as the words of each message.
fn told_words() -> Vec<String> {
    said_so()
        .into_iter()
        .filter_map(|input| match input {
            Input::Say { text, .. } => Some(text),
            _ => None,
        })
        .collect()
}

/// The input method marks `text` where the caret is (or over what it marked before), and the caret is `selected` in it (in UTF-16 units, as the system says).
fn mark(view: &Entity<ChatView>, text: &str, selected: Range<usize>, window: &mut Window, cx: &mut App) {
    let composer = view.read(cx).composer.clone();
    composer.update(cx, |input, cx| input.replace_and_mark_text_in_range(None, text, Some(selected), window, cx));
}

/// The word that was picked takes the place of what was marked, and is marked no more.
fn commit(view: &Entity<ChatView>, text: &str, window: &mut Window, cx: &mut App) {
    let composer = view.read(cx).composer.clone();
    composer.update(cx, |input, cx| input.replace_text_in_range(None, text, window, cx));
}

/// The field holds `text` and the caret is at its end, where it is for a person who has typed it.
fn typed(view: &Entity<ChatView>, text: &str, window: &mut Window, cx: &mut App) {
    let composer = view.read(cx).composer.clone();
    composer.update(cx, |input, cx| {
        input.set_value(text, window, cx);
        input.set_cursor_position(end_of(text), window, cx);
    });
}

/// The line and the character (in letters) of the caret in the field.
fn caret(view: &Entity<ChatView>, cx: &App) -> (u32, u32) {
    let at = view.read(cx).composer.read(cx).cursor_position();
    (at.line, at.character)
}

/// Whether the field holds text that is marked.
fn is_marked(view: &Entity<ChatView>, window: &mut Window, cx: &mut App) -> bool {
    let composer = view.read(cx).composer.clone();
    composer.update(cx, |input, cx| input.marked_text_range(window, cx)).is_some()
}

/// The field holds `value`, the caret is at the end of its last line, and the text is marked or not as `marked` says.
fn field_is(view: &Entity<ChatView>, value: &str, marked: bool, window: &mut Window, cx: &mut App, step: &str) {
    assert_eq!(view.read(cx).draft(cx), value, "{step}: what the field holds");
    let last = value.lines().count() as u32 - 1;
    let end = value.lines().last().map_or(0, |line| line.chars().count()) as u32;
    assert_eq!(caret(view, cx), (last, end), "{step}: the caret is at the end of the line that the composition is on");
    assert_eq!(is_marked(view, window, cx), marked, "{step}: whether the text is marked");
}

#[gpui_kit::test]
fn marked_text_is_in_the_draft_with_the_caret_on_its_line_through_a_composition_of_cjk_and_accents(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, up());
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(700.0)));
        window.bounds_changed(cx);
        typed(&view, "first line\nsecond ", window, cx);
        field_is(&view, "first line\nsecond ", false, window, cx, "before the composition");
        // Pinyin: the letters are marked as they are typed, then the word that is picked takes their place.
        mark(&view, "n", 1..1, window, cx);
        field_is(&view, "first line\nsecond n", true, window, cx, "one letter marked");
        mark(&view, "ni", 2..2, window, cx);
        field_is(&view, "first line\nsecond ni", true, window, cx, "two letters marked");
        commit(&view, "\u{4f60}", window, cx);
        field_is(&view, "first line\nsecond \u{4f60}", false, window, cx, "the word picked");
        mark(&view, "hao", 3..3, window, cx);
        field_is(&view, "first line\nsecond \u{4f60}hao", true, window, cx, "the next word marked");
        commit(&view, "\u{597d}", window, cx);
        field_is(&view, "first line\nsecond \u{4f60}\u{597d}", false, window, cx, "the next word picked");
        // A dead key: the accent is marked until the next letter completes it.
        mark(&view, "\u{b4}", 1..1, window, cx);
        field_is(&view, "first line\nsecond \u{4f60}\u{597d}\u{b4}", true, window, cx, "an accent marked");
        commit(&view, "\u{e9}", window, cx);
        field_is(&view, "first line\nsecond \u{4f60}\u{597d}\u{e9}", false, window, cx, "the letter with its accent");
        // A letter and a combining accent that an input method marks as one.
        mark(&view, "e\u{301}", 2..2, window, cx);
        field_is(&view, "first line\nsecond \u{4f60}\u{597d}\u{e9}e\u{301}", true, window, cx, "a combining accent marked");
        // Japanese: marked text that the person leaves (Escape: the input method marks nothing) takes its marked letters away and leaves the rest.
        mark(&view, "", 0..0, window, cx);
        field_is(&view, "first line\nsecond \u{4f60}\u{597d}\u{e9}", false, window, cx, "the composition cancelled");
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_caret_and_the_marked_text_stay_on_their_line_while_the_window_is_resized(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, up());
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(700.0)));
        window.bounds_changed(cx);
        let first = "a first line that is long enough to wrap in a narrow pane, and then some more words to be sure of it";
        typed(&view, &format!("{first}\nsecond "), window, cx);
        mark(&view, "\u{4f60}\u{597d}", 2..2, window, cx);
        let value = format!("{first}\nsecond \u{4f60}\u{597d}");
        field_is(&view, &value, true, window, cx, "marked, before the resize");
        for width in [520.0f32, 300.0, 410.0, 860.0] {
            window.resize(gpui_kit::size(px(width), px(700.0)));
            window.bounds_changed(cx);
            for _ in 0..3 {
                view.update(cx, |_, cx| cx.notify());
                window.render_frame(cx);
            }
            field_is(&view, &value, true, window, cx, &format!("marked, at {width} points"));
        }
        commit(&view, "\u{4f60}\u{597d}", window, cx);
        field_is(&view, &value, false, window, cx, "the word picked after the resizes");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_draft_that_still_has_marked_text_in_it_is_sent_with_every_character(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, up());
    forget_told();
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(700.0)));
        window.bounds_changed(cx);
        typed(&view, "say it: ", window, cx);
        commit(&view, "\u{4f60}\u{597d}", window, cx);
        mark(&view, "e\u{301}ka", 3..3, window, cx);
        assert!(is_marked(&view, window, cx), "the last of it is still marked");
        view.update(cx, |view, cx| {
            view.empty = false;
            view.send(window, cx);
        });
        assert_eq!(told_words(), ["say it: \u{4f60}\u{597d}e\u{301}ka"], "what was told to the agent is every character that was in the field");
    })
    .unwrap();
}
