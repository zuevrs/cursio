//! Text that is not ASCII, put through what cuts a line of the Cursor agent (Russian, Chinese, an emoji with a joiner, a letter apart from its accent):
//! no panic, and what comes out is cut between letters and is what the helper says it is.

use super::*;
use crate::testkit::hostile;

#[test]
fn a_line_of_the_cursor_agent_is_cut_between_clusters_to_so_many() {
    hostile::each_cut(12, |text, most| hostile::assert_cut_whole(text, most, &cut(text, most)));
}
