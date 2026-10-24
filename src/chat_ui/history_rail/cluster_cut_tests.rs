//! The row of an answer reads the first `READ` characters of it, and that window ends between whole clusters (b133: `answer_words` took
//! `chars().take(READ)`): an answer that begins with blank lines and then a flag, a family or a letter with its accent, so that the window ends
//! in it, says the whole of it or nothing, never a part of one.

use super::*;
use crate::testkit::hostile;

#[test]
fn the_window_that_a_row_reads_of_an_answer_ends_between_whole_clusters() {
    hostile::each_cluster_at_the_cut(READ, "tail", |what, line, kept| {
        // The `x` of the helper are blank lines here: what is read of them says nothing, so the row says what the window ends in and no more.
        let markdown = line.replace('x', "\n");
        assert_eq!(answer_words(&markdown), kept.trim_matches('x'), "{what}");
    });
}
