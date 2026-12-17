//! The draft drawn as what it says, in a window whose text field can leave characters out of its drawing (the feature `kit-styles`): what the field is given, where the caret goes with
//! the keys that go by a letter, what Backspace, Delete, Copy and Cut take, that a draft that comes back is read again, that an input method that is making up a word is let alone, and
//! that the words are the same bytes whatever is drawn. What the words say is `tests/draft_styles_map.rs`, as plain data.

use super::code_keys::{chosen, selection};
use super::format_keys::{field_with, select, undo, words};
use super::*;
use crate::chat_ui::draft_styles::{Look, Styled};
use gpui_kit::base::actions::SelectRight;
use gpui_kit::component::input::{Backspace, Copy, Cut, Delete, MoveLeft, MoveRight};
use std::ops::Range;

/// The characters that the field was told not to draw.
fn hidden(view: &Entity<ChatView>, cx: &TestAppContext) -> Vec<Range<usize>> {
    view.read_with(cx, |view, cx| view.composer.read(cx).hidden_ranges().to_vec())
}

/// Where the caret is.
fn caret(view: &Entity<ChatView>, cx: &TestAppContext) -> usize {
    selection(view, cx).end
}

/// The field holds what its words say of themselves: nothing drifted while they were written over, taken back, put in or brought back.
fn in_step(view: &Entity<ChatView>, cx: &TestAppContext, step: &str) {
    let text = words(view, cx);
    assert_eq!(hidden(view, cx), Styled::of(&text, Look::Formatted, &[]).hidden, "{step}: what is left out of the drawing is what {text:?} says");
}

/// The caret is put at `at`, and the window is let to settle.
fn put_caret(view: &Entity<ChatView>, cx: &mut TestAppContext, at: usize) {
    cx.update(|cx| select(view, at..at, cx));
    cx.run_until_parked();
}

/// A key's action, as the window hears it, and the window let to settle.
fn key(cx: &mut TestAppContext, handle: AnyWindowHandle, action: Box<dyn gpui_kit::Action>) {
    dispatch_action(cx, handle, action);
}

/// The words that the last Copy or Cut put on the clipboard.
fn clipboard(cx: &mut TestAppContext) -> Option<String> {
    cx.update(|cx| cx.read_from_clipboard().and_then(|item| item.text()))
}

#[gpui_kit::test]
fn the_marks_of_the_draft_are_given_to_the_field_and_the_words_are_not_touched(cx: &mut TestAppContext) {
    let text = "a **b** `c` f";
    let (_guard, _handle, view) = field_with(cx, text, 0..0);
    cx.run_until_parked();
    assert_eq!(hidden(&view, cx), vec![2..4, 5..7, 8..9, 10..11]);
    assert_eq!(words(&view, cx), text, "the words are the Markdown that is sent, drawn or not");
    // The other look draws them as written, in the same field, and back.
    view.update(cx, |view, cx| view.draft_look_flip(cx));
    cx.run_until_parked();
    assert!(hidden(&view, cx).is_empty());
    assert_eq!(words(&view, cx), text);
    view.update(cx, |view, cx| view.draft_look_flip(cx));
    cx.run_until_parked();
    assert_eq!(hidden(&view, cx), vec![2..4, 5..7, 8..9, 10..11]);
    assert_eq!(words(&view, cx), text);
}

#[gpui_kit::test]
fn right_and_left_cross_what_is_not_drawn_with_one_press_for_each_letter_that_is_seen(cx: &mut TestAppContext) {
    let (_guard, handle, view) = field_with(cx, "a **b** c", 0..0);
    cx.run_until_parked();
    let mut walked = Vec::new();
    for _ in 0..5 {
        key(cx, handle, Box::new(MoveRight));
        walked.push(caret(&view, cx));
    }
    // After a, after the space (before the stars), after b (before the closing stars), after the space, after c.
    assert_eq!(walked, vec![1, 2, 5, 8, 9]);
    let mut back = Vec::new();
    for _ in 0..5 {
        key(cx, handle, Box::new(MoveLeft));
        back.push(caret(&view, cx));
    }
    assert_eq!(back, vec![8, 7, 4, 1, 0]);
    assert_eq!(words(&view, cx), "a **b** c", "no key wrote a byte");
}

#[gpui_kit::test]
fn shift_and_right_widens_a_selection_by_the_letters_that_are_seen(cx: &mut TestAppContext) {
    let (_guard, handle, view) = field_with(cx, "a **bc** d", 1..1);
    cx.run_until_parked();
    key(cx, handle, Box::new(SelectRight));
    assert_eq!(chosen(&view, cx), " ", "one letter that is seen, which is the space");
    key(cx, handle, Box::new(SelectRight));
    assert_eq!(chosen(&view, cx), " **b", "the next is b, and the stars that stand before it are crossed with it");
}

#[gpui_kit::test]
fn backspace_takes_the_letter_that_is_seen_and_one_undo_gives_it_back(cx: &mut TestAppContext) {
    let text = "a **bc** d";
    let (_guard, handle, view) = field_with(cx, text, 0..0);
    cx.run_until_parked();
    put_caret(&view, cx, 8);
    key(cx, handle, Box::new(Backspace));
    assert_eq!(words(&view, cx), "a **b** d", "the c, and not a star");
    in_step(&view, cx, "after Backspace");
    undo(cx, handle);
    assert_eq!(words(&view, cx), text, "one Undo is one key");
    in_step(&view, cx, "after Undo");
}

#[gpui_kit::test]
fn backspace_at_the_last_letter_of_a_mark_takes_the_stars_with_it(cx: &mut TestAppContext) {
    let text = "a **b** d";
    let (_guard, handle, view) = field_with(cx, text, 0..0);
    cx.run_until_parked();
    put_caret(&view, cx, 7);
    key(cx, handle, Box::new(Backspace));
    assert_eq!(words(&view, cx), "a  d", "the b was the last letter of its mark, so the stars went with it");
    in_step(&view, cx, "after Backspace");
    undo(cx, handle);
    assert_eq!(words(&view, cx), text);
    in_step(&view, cx, "after Undo");
}

#[gpui_kit::test]
fn delete_takes_the_letter_that_is_seen_after_the_caret(cx: &mut TestAppContext) {
    let (_guard, handle, view) = field_with(cx, "a **bc** d", 0..0);
    cx.run_until_parked();
    put_caret(&view, cx, 1);
    key(cx, handle, Box::new(Delete));
    assert_eq!(words(&view, cx), "a**bc** d", "the space, which is the letter that is seen after the caret");
    in_step(&view, cx, "after Delete");
}

#[gpui_kit::test]
fn copy_takes_the_stars_of_a_mark_whose_words_are_all_selected_and_cut_leaves_none_behind(cx: &mut TestAppContext) {
    let (_guard, handle, view) = field_with(cx, "a **bold** b", 4..8);
    cx.run_until_parked();
    key(cx, handle, Box::new(Copy));
    assert_eq!(clipboard(cx).as_deref(), Some("**bold**"));
    assert_eq!(words(&view, cx), "a **bold** b");
    // Part of the words is part of the words.
    cx.update(|cx| select(&view, 5..7, cx));
    cx.run_until_parked();
    key(cx, handle, Box::new(Copy));
    assert_eq!(clipboard(cx).as_deref(), Some("ol"));
    cx.update(|cx| select(&view, 4..8, cx));
    cx.run_until_parked();
    key(cx, handle, Box::new(Cut));
    assert_eq!(clipboard(cx).as_deref(), Some("**bold**"));
    assert_eq!(words(&view, cx), "a  b", "no stars are left to be drawn as they are");
    in_step(&view, cx, "after Cut");
}

#[gpui_kit::test]
fn writing_over_the_words_of_a_mark_keeps_the_mark_and_the_hidden_places_follow_the_edit(cx: &mut TestAppContext) {
    let (_guard, handle, view) = field_with(cx, "a **bold** b", 4..8);
    cx.update_window(handle, |_, window, cx| {
        let composer = view.read(cx).composer.clone();
        composer.update(cx, |field, cx| field.replace("X", window, cx));
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(words(&view, cx), "a **X** b");
    assert_eq!(hidden(&view, cx), vec![2..4, 5..7]);
}

#[gpui_kit::test]
fn a_draft_that_comes_back_is_read_again_from_its_words(cx: &mut TestAppContext) {
    let (_guard, handle, view) = field_with(cx, "plain words", 0..0);
    cx.run_until_parked();
    assert!(hidden(&view, cx).is_empty());
    for _ in 0..2 {
        // The second time is the same words over themselves, as a draft that is restored over the one that is there.
        cx.update_window(handle, |_, window, cx| {
            let composer = view.read(cx).composer.clone();
            composer.update(cx, |field, cx| field.set_value("x **y** and `z`", window, cx));
        })
        .unwrap();
        cx.run_until_parked();
        assert_eq!(hidden(&view, cx), vec![2..4, 5..7, 12..13, 14..15]);
        assert_eq!(words(&view, cx), "x **y** and `z`");
    }
}

#[gpui_kit::test]
fn a_caret_that_is_put_inside_the_stars_is_not_left_there(cx: &mut TestAppContext) {
    let (_guard, _handle, view) = field_with(cx, "a **b** c", 0..0);
    cx.run_until_parked();
    for inside in [3usize, 6] {
        put_caret(&view, cx, inside);
        let at = caret(&view, cx);
        let stuck = hidden(&view, cx).into_iter().find(|range| range.start < at && at < range.end);
        assert!(stuck.is_none(), "a caret put at {inside} is not left inside {stuck:?}");
    }
}

#[gpui_kit::test]
fn an_input_method_that_is_making_up_a_word_is_let_alone(cx: &mut TestAppContext) {
    let (_guard, handle, view) = field_with(cx, "a **b** c", 4..4);
    cx.run_until_parked();
    assert!(view.read_with(cx, |view, cx| view.draft_read(cx).is_some()), "the draft is read as it stands");
    cx.update_window(handle, |_, window, cx| {
        let composer = view.read(cx).composer.clone();
        composer.update(cx, |field, cx| field.replace_and_mark_text_in_range(None, "ni", Some(2..2), window, cx));
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(words(&view, cx), "a **nib** c");
    assert!(view.read_with(cx, |view, cx| view.draft_read(cx).is_none()), "no key of the draft acts on letters that are marked");
    cx.update_window(handle, |_, window, cx| {
        let composer = view.read(cx).composer.clone();
        composer.update(cx, |field, cx| field.unmark_text(window, cx));
    })
    .unwrap();
    // The system lets go of the word and tells nobody: the Thread finds it out when the keyboard leaves the field or the next key comes (`composer_settle`).
    cx.update_window(handle, |_, window, cx| view.update(cx, |this, cx| this.composer_let_go(window, cx))).unwrap();
    cx.run_until_parked();
    assert!(view.read_with(cx, |view, cx| view.draft_read(cx).is_some()), "and they do again when the word is done");
    assert_eq!(hidden(&view, cx), vec![2..4, 7..9]);
}

#[gpui_kit::test]
fn a_passage_that_is_quoted_in_goes_in_as_it_is_written_and_the_marks_before_it_stay_drawn(cx: &mut TestAppContext) {
    let (_guard, handle, view) = field_with(cx, "a **b** c", 9..9);
    cx.run_until_parked();
    let wrote = cx.update_window(handle, |_, window, cx| view.update(cx, |this, cx| this.quote_into_draft("use **kwargs and `x`", window, cx))).unwrap();
    cx.run_until_parked();
    assert!(wrote);
    let text = words(&view, cx);
    assert!(text.starts_with("a **b** c"), "{text:?}");
    assert!(text.contains("> use **kwargs and `x`"), "the passage is in as it was said: {text:?}");
    in_step(&view, cx, "after the quote");
    assert_eq!(hidden(&view, cx)[..2], [2..4, 5..7], "the marks that stood before it are drawn as they were");
    undo(cx, handle);
    assert_eq!(words(&view, cx), "a **b** c", "one Undo takes the quote back");
    in_step(&view, cx, "after Undo");
}

#[gpui_kit::test]
fn dictated_words_are_written_at_the_caret_as_the_keyboard_would_and_the_marks_after_them_move_along(cx: &mut TestAppContext) {
    // What is dictated comes in through `type_text`, as the window's dictation does it: a stand-in for the recognizer, and the very call.
    let (_guard, handle, view) = field_with(cx, "a **b** c ", 2..2);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| view.update(cx, |this, cx| this.type_text("said ", window, cx))).unwrap();
    cx.run_until_parked();
    assert_eq!(words(&view, cx), "a said **b** c ");
    assert_eq!(caret(&view, cx), 7, "the caret is after the words that were said");
    assert_eq!(hidden(&view, cx), vec![7..9, 10..12], "the stars are left out where they moved to");
    in_step(&view, cx, "after the dictated words");
    undo(cx, handle);
    assert_eq!(words(&view, cx), "a **b** c ");
    in_step(&view, cx, "after Undo");
}

#[gpui_kit::test]
fn the_draft_is_given_nothing_where_it_is_too_long_to_be_read_at_every_key(cx: &mut TestAppContext) {
    let long = format!("**b** {}", "word ".repeat(crate::chat_ui::draft_styles::MOST / 4));
    let (_guard, _handle, view) = field_with(cx, &long, 0..0);
    cx.run_until_parked();
    assert!(hidden(&view, cx).is_empty());
    assert_eq!(words(&view, cx), long);
}
