//! Text that is not ASCII, put through what makes the title of a session (Russian, Chinese, an emoji with a joiner, a letter apart from its accent):
//! no panic, and what comes out is cut between letters and is what the helper says it is.

use super::*;
use crate::testkit::hostile;

#[test]
fn the_words_of_a_title_are_apart_by_one_space_and_have_no_control_or_turning_mark() {
    hostile::each_cut(0, |text, _| {
        let out = words_of(text);
        assert!(!out.contains("  ") && out == out.trim(), "{out:?}");
        assert!(out.chars().all(|c| !c.is_control() && !matches!(c, '\u{61c}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')), "{out:?}");
    });
}

#[test]
fn a_title_is_cut_between_clusters_to_so_many() {
    hostile::each_cut(12, |text, most| hostile::assert_cut_whole(text, most, &shorten(text, most)));
}
