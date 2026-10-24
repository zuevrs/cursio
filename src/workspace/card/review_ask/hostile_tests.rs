//! Text that is not ASCII, put through what holds a request in a tooltip (Russian, Chinese, an emoji with a joiner, a letter apart from its accent):
//! no panic, and what comes out is cut between clusters.

use super::*;
use crate::testkit::hostile;

#[test]
fn a_request_in_a_tooltip_is_cut_between_clusters_to_a_few_hundred() {
    hostile::each_cut(0, |text, _| {
        let eight = format!("{text} {text} {text} {text} {text} {text} {text} {text}");
        for said in [text.to_string(), hostile::long_of(text, 321), hostile::long_of(&eight, 321)] {
            hostile::assert_cut_whole(&said, 321, &clipped(&said));
        }
    });
}
