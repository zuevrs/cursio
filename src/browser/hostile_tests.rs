//! Text that is not ASCII, put through what shortens the text of a page (Russian, Chinese, an emoji with a joiner, a letter apart from its accent):
//! no panic, and what comes out is cut between letters and is what the helper says it is.

use super::*;
use crate::testkit::hostile;

#[test]
fn the_text_of_a_page_is_one_line_with_no_control_character_whatever_it_is_written_in() {
    hostile::each_cut(0, |text, _| {
        let out = squash(text);
        assert!(!out.chars().any(char::is_control) && !out.contains("  ") && out == out.trim(), "{out:?}");
        let without: String = text.chars().filter(|ch| !ch.is_control()).collect();
        assert_eq!(hostile::bare(&out), hostile::bare(&without));
    });
}

#[test]
fn a_text_is_shortened_between_letters_to_so_many() {
    hostile::each_cut(12, |text, most| hostile::assert_cut(text, most, &shorten(text, most)));
}
