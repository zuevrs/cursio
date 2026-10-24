//! Text that is not ASCII, put through what reads why an agent wants a link opened (Russian, Chinese, an emoji with a joiner, a letter apart from its accent):
//! no panic, and what comes out is one line, cut between clusters.

use super::*;
use crate::testkit::hostile;

#[test]
fn what_an_agent_says_it_wants_a_link_for_is_one_line_cut_between_clusters_to_so_many() {
    hostile::each_cut(0, |text, _| {
        for said in [text.to_string(), hostile::long_of(text, MOST_MESSAGE)] {
            let params = json!({"mode": "url", "url": "https://example.com/x", "message": said});
            let link = link_of(&params).expect("a plain address is a link");
            let line: String = said.split_whitespace().collect::<Vec<_>>().join(" ").chars().filter(|ch| !ch.is_control()).collect();
            assert!(!link.message.contains('\n'), "{:?}", link.message);
            hostile::assert_cut_whole(&line, MOST_MESSAGE, &link.message);
        }
    });
}
