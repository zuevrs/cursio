//! What the lints of the Thread's gaps and edges (`thread_gaps_lint`, `thread_edges_lint`) found and that was mended, one test for each: each of them
//! was red on the drawing as it was before, and says the fact that the mend made.

use super::thread_dump::{Dump, dump, open};
use super::thread_scenes::scenes;
use super::*;
use crate::chat_ui::tests::thread_set::TOLERANCE;

/// The note of the state `error_row` is the third item of the Thread (`chat-note-2`): its row, how high the note itself is (what the row holds
/// besides the room above it) and how far the top of its words is under the top of that.
fn note_in(drawn: &Dump) -> (f32, f32) {
    let row = drawn.rows.iter().find(|row| row.item == 2).expect("the row of the note");
    let words = drawn.square("chat-note-2").expect("the words of the note");
    (row.bottom - row.top - row.gap, words.1 - (row.top + row.gap))
}

/// A note is as high with `Details` at the end of its line as it is without, and its words stand at the top of its row at any width: a narrow pane cuts
/// the line and brings the button, which was a row 5.5 points taller than the note of a wide pane, under it the rows 5.5 lower, and the words 2.5 down
/// in the row (found by the lint of the gaps: the room over the note was 30.5 and under it 3, where a wide pane has 28 and 0). The button is a box
/// that stands out of the line, centred on it, as the box of a row of work does.
#[gpui_kit::test]
fn a_note_with_details_is_as_high_as_one_without_and_its_words_stand_at_the_top_of_its_row(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let scene = scenes().into_iter().find(|scene| scene.name == "error_row").expect("the state that has a note");
    let (_guard, handle, _terminal, view) = open(cx, &scene);
    let narrow = dump(cx, handle, &view, 410.0);
    let wide = dump(cx, handle, &view, 1100.0);

    let button = narrow.square("chat-note-more-2").expect("a pane of 410 cuts the line of the note and shows `Details`");
    assert!(wide.square("chat-note-more-2").is_none(), "a pane of 1100 holds the line whole and shows no button");

    let ((narrow_high, narrow_down), (wide_high, wide_down)) = (note_in(&narrow), note_in(&wide));
    assert!((narrow_high - wide_high).abs() <= TOLERANCE, "the note is {narrow_high} high with `Details` and {wide_high} without");
    assert!(narrow_down.abs() <= TOLERANCE && wide_down.abs() <= TOLERANCE, "its words begin at the top of its row: {narrow_down} and {wide_down} under it");

    let words = narrow.square("chat-note-2").expect("the words of the note");
    let (button_middle, words_middle) = (button.1 + button.3 / 2.0, words.1 + words.3 / 2.0);
    assert!((button_middle - words_middle).abs() <= TOLERANCE, "the button is centred on the line of the words: {button_middle} against {words_middle}");
    assert!(button.3 >= PILL - TOLERANCE, "the button is as high as the other small buttons of a row, so that a thumb finds it: {}", button.3);
}
