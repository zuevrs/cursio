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
            // MENDED with b2735: the line that is cut is what is left when the characters that turn a line round are gone (`wire::without_turning`).
            let line: String = crate::wire::without_turning(&said).split_whitespace().collect::<Vec<_>>().join(" ").chars().filter(|ch| !ch.is_control()).collect();
            assert!(!link.message.contains('\n'), "{:?}", link.message);
            hostile::assert_cut_whole(&line, MOST_MESSAGE, &link.message);
        }
    });
}

/// b2735: what an agent says it wants a link for is read from the left as it stands, as what it says of itself is: none of the characters that turn a line round (`wire::is_turning`) is in it,
/// and a reason of nothing else is no reason.
#[test]
fn what_an_agent_says_it_wants_a_link_for_has_none_of_the_characters_that_turn_the_text_round() {
    let turning: Vec<char> = ('\u{2000}'..='\u{2fff}').filter(|ch| crate::wire::is_turning(*ch)).collect();
    assert_eq!(turning.len(), 9);
    for ch in &turning {
        let params = json!({"mode": "url", "url": "https://example.com/x", "message": format!("pay{ch} gpj.exe")});
        assert_eq!(link_of(&params).expect("a plain address is a link").message, "pay gpj.exe", "{ch:?} is no part of the reason");
    }
    let params = json!({"mode": "url", "url": "https://example.com/x", "message": turning.iter().collect::<String>()});
    assert_eq!(link_of(&params).expect("a plain address is a link").message, "", "a reason of nothing else is none");
}
