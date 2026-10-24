//! Text that is not ASCII, put through what lays out the words of a tooltip (Russian, Chinese, an emoji with a joiner, a letter apart from its accent):
//! no panic, and what comes out is one line in at most so many letters, cut between clusters.

use super::*;
use crate::testkit::hostile;

#[test]
fn the_words_of_a_tooltip_are_one_line_cut_between_clusters_to_so_many() {
    hostile::each_cut(12, |text, most| {
        // The words as they are laid out and not cut (the same call with all the room there is).
        let whole = tip_words(text, usize::MAX);
        let out = tip_words(text, most);
        assert!(!out.contains(['\n', '\t']), "{out:?} is not a line");
        hostile::assert_cut_whole(&whole, most, &out);
    });
}
