//! Text that is not ASCII, put through what shows the end of a long path (Russian, Chinese, an emoji with a joiner, a letter apart from its accent):
//! no panic, and what comes out is the end of the text, cut between clusters.

use super::*;
use crate::testkit::hostile;

#[test]
fn the_end_of_a_long_path_is_cut_between_clusters_to_so_many() {
    hostile::each_cut(12, |text, most| hostile::assert_cut_tail(text, most, &tail(text, most)));
}
