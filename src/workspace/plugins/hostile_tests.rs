//! Text that is not ASCII, put through what cuts the first line of what a plugin said (Russian, Chinese, an emoji with a joiner, a letter apart from its accent):
//! no panic, and what comes out is cut between clusters.

use super::*;
use crate::testkit::hostile;

#[test]
fn the_first_line_of_what_a_plugin_said_is_cut_between_clusters_to_so_many() {
    hostile::each_cut(12, |text, most| {
        // The characters that turn a line round are left out of what a plugin said (`wire::is_turning`), so the start of the text that is owed is the start of the text without them.
        let owed: String = text.chars().filter(|ch| !crate::wire::is_turning(*ch)).collect();
        hostile::assert_cut_whole(&owed, most, &cut(text, most));
    });
}
