//! Text that is not ASCII, put through what cuts what goes to the next agent (Russian, Chinese, an emoji with a joiner, a letter apart from its accent):
//! no panic, and what comes out is cut between letters and is what the helper says it is.

use super::*;
use crate::testkit::hostile;

#[test]
fn a_text_is_cut_between_letters_to_so_many_and_says_that_it_was() {
    hostile::each_cut(12, |text, most| {
        let (out, was_cut) = cut(text, most);
        hostile::assert_cut(text, most, &out);
        assert_eq!(was_cut, text.chars().count() > most);
    });
}

#[test]
fn the_first_lines_that_are_in_so_many_bytes_are_whole_lines_and_the_rest_is_counted() {
    hostile::each_cut(40, |text, most| {
        for body in [text.to_string(), format!("{text}\n{text}\n{text}"), format!("{text}\r\n{text}\r\n")] {
            let (kept, left) = clip_lines(&body, most);
            assert!(kept.len() <= most || kept.lines().count() <= 1 || body.len() <= most, "{} bytes of {most}", kept.len());
            assert!(hostile::bare(&body).starts_with(&hostile::bare(&kept)), "{kept:?}");
            assert_eq!(kept.lines().count() + left, body.lines().count(), "{kept:?} and {left} left of {body:?}");
        }
    });
}
