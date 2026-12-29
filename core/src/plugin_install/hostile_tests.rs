//! Text that is not ASCII, put through what caps the text of a catalog entry (Russian, Chinese, an emoji with a joiner, a letter apart from its accent):
//! no panic, and what comes out is cut between clusters.

use super::*;
use crate::testkit::hostile;

#[test]
fn the_text_of_a_catalog_entry_is_cut_between_clusters_to_so_many() {
    hostile::each_cut(12, |text, most| hostile::assert_cut_whole(text.trim(), most, &cap_text(text, most)));
}
