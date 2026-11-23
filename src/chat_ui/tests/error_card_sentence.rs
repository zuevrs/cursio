//! What the card of a failed turn counts when it decides whether a line of what the program said needs `more` (b2587): a sentence is drawn in the window's own face, whose glyphs are
//! narrower than the mono font's, so it never needs `more` where the mono count would say so for a line that fits, and never the other way.

use crate::chat_ui::cards::{details_need_more, sentence_needs_more};

#[test]
fn a_sentence_has_its_more_where_the_mono_count_would_have_it_or_later() {
    let mut later = false;
    for letters in (20..600).step_by(7) {
        let text = "ab ".repeat(letters / 3);
        for width in [160.0, 240.0, 300.0, 420.0] {
            let (mono, own) = (details_need_more(&text, width), sentence_needs_more(&text, width));
            assert!(!own || mono, "a sentence of {letters} letters in {width} points needs more in its own face and not in the mono one");
            later |= mono && !own;
        }
    }
    assert!(later, "the narrower face has room for what the mono count calls too long in at least one of these");
}

#[test]
fn a_sentence_that_runs_over_three_lines_has_its_more_and_a_short_one_has_none() {
    assert!(!sentence_needs_more("one line", 300.0));
    assert!(sentence_needs_more(&"word ".repeat(400), 300.0));
    assert!(!sentence_needs_more("", -5.0));
}
