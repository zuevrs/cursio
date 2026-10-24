//! Text that is not ASCII, put through what cuts a text on a block of a surface (Russian, Chinese, an emoji with a joiner, a letter apart from its accent):
//! no panic, and what comes out is cut between clusters.

use super::*;
use crate::testkit::hostile;

#[test]
fn a_text_on_a_block_is_cut_between_clusters_to_so_many_and_an_ellipsis() {
    hostile::each_cut(12, |text, most| hostile::assert_cut_whole(text, most + 1, &clip_chars(text, most)));
}
