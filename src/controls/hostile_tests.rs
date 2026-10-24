//! Text that is not ASCII, put through what says the reason of a failure (Russian, Chinese, an emoji with a joiner, a letter apart from its accent):
//! no panic, and what comes out is one line cut between clusters.

use super::*;
use crate::testkit::hostile;

#[test]
fn the_reason_of_a_failure_is_one_line_cut_between_clusters_to_so_many() {
    hostile::each_cut(0, |text, _| {
        for said in [text.to_string(), hostile::long_of(text, REASON_LETTERS), format!("\n\n  {text}\n{text}")] {
            let out = reason_line(&said);
            assert!(!out.contains('\n'), "{out:?} is not a line");
            hostile::assert_cut_whole(&said, REASON_LETTERS + 1, &out);
        }
    });
}
