//! Text that is not ASCII, put through what cuts the value of a chip of the Thread (Russian, Chinese, an emoji with a joiner, a letter apart from its accent):
//! no panic, and what comes out is cut between letters and is what the helper says it is.

use super::*;
use crate::testkit::hostile;

#[test]
fn a_value_for_a_chip_is_cut_between_clusters_to_so_many() {
    hostile::each_cut(12, |text, most| hostile::assert_cut_whole(text, most, &short(text, most)));
}
