//! Text that is not ASCII, put through what cuts a line of a note (Russian, Chinese, an emoji with a joiner, a letter apart from its accent):
//! no panic, and what comes out is cut between letters and is what the helper says it is.

use super::*;
use crate::testkit::hostile;

#[test]
fn a_line_of_a_note_is_cut_at_a_word_or_a_letter_and_ends_with_the_mark() {
    hostile::each_cut(24, |text, width| {
        let fits = |piece: &str, _: bool| piece.chars().count() <= width;
        for line in [text.to_string(), format!("{text} {text}"), text.repeat(10)] {
            let out = cut_at_a_word(&line, &fits);
            assert!(out.ends_with('\u{2026}') && out.chars().count() <= width.max(1), "{out:?} for {width}");
            assert!(line.starts_with(out.strip_suffix('\u{2026}').unwrap_or(&out)), "{out:?}");
            hostile::assert_cut_whole(&line, width, &out);
        }
    });
}
