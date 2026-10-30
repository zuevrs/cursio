//! The words of an answer that are in angle brackets and are no tags (b459): `Vec<String>` and `use <your-key> here` in the middle of a sentence, and a line that
//! holds only `<done>`. The library that sets the Markdown reads `<name>` as HTML and drew a tag that has no look in the window as nothing, and a line of one tag
//! took the Markdown of the lines under it away (`angles` says how the words are set now). What a person reads is what a selection holds, so these tests select
//! the whole of an answer and read it (`answer_copy` has the way).

use super::answer_copy::{one_line, selected_and_copied};
use super::*;

#[gpui_kit::test]
fn a_reply_that_names_a_placeholder_and_a_type_in_angle_brackets_shows_both_as_text(cx: &mut TestAppContext) {
    let (held, copied) = selected_and_copied(cx, "Put your key in the file: use <your-key> here and Vec<String> there.");
    assert!(one_line(&held).contains("<your-key>"), "the placeholder is on the screen as the words it was written as: {held:?}");
    assert!(one_line(&held).contains("Vec<String>"), "the type is on the screen as it was written: {held:?}");
    assert_eq!(held, copied);
}

#[gpui_kit::test]
fn the_types_of_a_language_in_prose_are_on_the_screen_as_they_were_written(cx: &mut TestAppContext) {
    let (held, _) = selected_and_copied(cx, "It returns Vec<u8>, takes Option<usize> and Box<dyn Error>, and Result<(), Error> in the end.");
    let words = one_line(&held);
    for written in ["Vec<u8>", "Option<usize>", "Box<dyn Error>", "Result<(), Error>"] {
        assert!(words.contains(written), "{written} is on the screen as it was written: {words:?}");
    }
}

#[gpui_kit::test]
fn the_tags_that_the_library_draws_stay_markup_and_the_words_in_code_stay_as_they_are(cx: &mut TestAppContext) {
    let (held, _) = selected_and_copied(cx, "Water is H<sub>2</sub>O, press <kbd>Ctrl</kbd> and then `Vec<String>`, as <b>bold</b> words.<br>That is all.");
    let words = one_line(&held);
    assert!(words.contains("H2O") && words.contains("Ctrl") && words.contains("bold") && words.contains("That is all."), "the words of the tags are on the screen: {words:?}");
    assert!(!words.contains("<sub>") && !words.contains("<kbd>") && !words.contains("<b>") && !words.contains("<br>"), "and the tags are not: {words:?}");
    assert!(words.contains("Vec<String>") && !words.contains('\\'), "the words in code are as they were written, with no sign of an escape in them: {words:?}");
}

#[gpui_kit::test]
fn a_lone_tag_on_its_own_line_leaves_the_words_after_it_on_the_screen(cx: &mut TestAppContext) {
    let (held, _) = selected_and_copied(cx, "before\n\n<done>\nafter\n\nlast");
    let words = one_line(&held);
    assert!(words.contains("before") && words.contains("after") && words.contains("last"), "all the prose is on the screen: {words:?}");
}

#[gpui_kit::test]
fn a_lone_tag_on_its_own_line_is_on_the_screen_as_the_word_it_was_written_as(cx: &mut TestAppContext) {
    let (held, _) = selected_and_copied(cx, "before\n\n<done>\nafter **bold** words\n\nlast");
    let words = one_line(&held);
    assert!(words.contains("<done>"), "the word in angle brackets is on the screen: {words:?}");
    assert!(words.contains("after bold words"), "and the words after it are set as prose, with their own marks: {words:?}");
}
