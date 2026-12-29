//! Text that is not ASCII, put through what cuts a line of what a tool call shows (Russian, Chinese, an emoji with a joiner, a letter apart from its accent):
//! no panic, and what comes out is cut between clusters.

use super::*;
use crate::testkit::hostile;

#[test]
fn a_line_of_a_tool_call_is_cut_between_clusters_to_so_many() {
    hostile::each_cut(12, |text, most| hostile::assert_cut_whole(text, most, &cut(text, most)));
}
