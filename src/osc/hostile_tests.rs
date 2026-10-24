//! Text that is not ASCII, put through what makes one line of the words that a program sets in a title or a notification (Russian, Chinese, an emoji with a joiner, a letter apart from its accent):
//! no panic, and what comes out is one line cut between clusters.

use super::*;
use crate::testkit::hostile;

#[test]
fn the_words_a_program_sets_are_one_line_cut_between_clusters_to_so_many() {
    hostile::each_cut(12, |text, most| {
        // The words as they are made one line and not cut (the same call with all the room there is).
        let whole = clean(text, usize::MAX);
        let out = clean(text, most);
        assert!(!out.contains(['\n', '\t']), "{out:?} is not a line");
        hostile::assert_cut_whole(&whole, most, &out);
    });
}
