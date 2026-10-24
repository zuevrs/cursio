//! Text that is not ASCII, put through what cuts the first line of what a plugin said (Russian, Chinese, an emoji with a joiner, a letter apart from its accent):
//! no panic, and what comes out is cut between clusters.

use super::*;
use crate::testkit::hostile;

#[test]
fn the_first_line_of_what_a_plugin_said_is_cut_between_clusters_to_so_many() {
    hostile::each_cut(12, |text, most| hostile::assert_cut_whole(text, most, &cut(text, most)));
}
