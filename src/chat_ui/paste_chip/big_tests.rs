//! What is too big for ⇧⌘V to put in the field as it is: over a megabyte or over ten thousand lines (`too_big_for_the_field`), and that the line that says so names the key that forces the words.

use super::*;

fn lines(count: usize) -> String {
    "x\n".repeat(count)
}

#[test]
fn a_megabyte_is_the_most_and_one_byte_more_is_too_big() {
    assert!(!too_big_for_the_field(&"a".repeat(MOST_BYTES_AS_TEXT)));
    assert!(too_big_for_the_field(&"a".repeat(MOST_BYTES_AS_TEXT + 1)));
}

#[test]
fn the_megabyte_is_counted_in_bytes_and_not_in_characters() {
    // A character of three bytes: 300,000 of them are 900,000 bytes, which the field takes, and 400,000 are 1.2 MB, which it does not.
    assert!(!too_big_for_the_field(&"\u{20ac}".repeat(300_000)));
    assert!(too_big_for_the_field(&"\u{20ac}".repeat(400_000)));
}

#[test]
fn ten_thousand_lines_are_the_most_and_a_last_line_with_no_end_is_a_line() {
    assert!(!too_big_for_the_field(&lines(MOST_LINES_AS_TEXT)));
    assert!(too_big_for_the_field(&lines(MOST_LINES_AS_TEXT + 1)));
    let open = format!("{}y", lines(MOST_LINES_AS_TEXT - 1));
    assert!(!too_big_for_the_field(&open), "the ten thousandth line has no end and is the last of them");
    let one_more = format!("{}y", lines(MOST_LINES_AS_TEXT));
    assert!(too_big_for_the_field(&one_more), "and a line after ten thousand whole ones is the ten thousand and first");
}

#[test]
fn small_words_and_none_are_the_fields() {
    assert!(!too_big_for_the_field(""));
    assert!(!too_big_for_the_field("one line"));
    assert!(!too_big_for_the_field(&"a line of words\n".repeat(500)));
}

#[test]
fn the_line_that_says_the_words_were_kept_names_the_key_that_forces_them() {
    let key = crate::keymap::live::chord_or("\u{21e7}\u{2318}V", "ctrl-shift-v");
    assert!(big_words().contains(key), "{:?} does not name {key:?}", big_words());
}
