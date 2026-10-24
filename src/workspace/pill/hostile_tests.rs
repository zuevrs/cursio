//! Text that is not ASCII, put through what shortens the name of a tab on the pill that says another program opened one (Russian, Chinese, an emoji with a joiner,
//! a letter apart from its accent): no panic, and what comes out is one line cut between clusters.

use super::*;
use crate::testkit::hostile;

#[test]
fn the_name_of_a_tab_on_the_pill_is_one_line_cut_between_clusters_to_so_many() {
    hostile::each_cut(12, |text, most| {
        let out = short(text, most);
        assert!(!out.contains(['\n', '\t']), "{out:?} is not a line");
        hostile::assert_cut_whole(text, most, &out);
    });
}
