//! Text that is not ASCII, put through what makes the line of a step on a card of the overview (Russian, Chinese, an emoji with a joiner, a letter apart from its accent):
//! no panic, and what comes out is one line cut between clusters.

use super::*;
use crate::testkit::hostile;

#[test]
fn the_line_of_a_step_is_one_line_cut_between_clusters_to_so_many() {
    hostile::each_cut(0, |text, _| {
        for said in [text.to_string(), hostile::long_of(text, MOST_LETTERS), format!("\n  {text}\n{text}")] {
            let out = one_line(&said);
            assert!(!out.contains('\n'), "{out:?} is not a line");
            hostile::assert_cut_whole(&said, MOST_LETTERS, &out);
        }
    });
}
