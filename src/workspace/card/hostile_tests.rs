//! Text that is not ASCII, put through what cuts a path for a card (Russian, Chinese, an emoji with a joiner, a letter apart from its accent):
//! no panic, and what comes out is cut between letters and is what the helper says it is.

use super::*;
use crate::testkit::hostile;

#[test]
fn a_path_cut_from_its_middle_for_a_card_is_in_so_many_letters() {
    hostile::each_cut(30, |text, most| {
        for path in [text.to_string(), format!("{text}/{text}/{text}.rs"), format!("src/{text}/"), format!("/{text}")] {
            let out = middle(&path, most);
            assert!(out.chars().count() <= most.max(1), "{} letters in {out:?} for {most}", out.chars().count());
        }
        // A name with no folder in it is cut in its own middle, each end of the cut a whole cluster.
        for name in [text.replace('/', "_"), format!("{}.rs", text.replace('/', "_"))] {
            hostile::assert_cut_ends(&name, most.max(1), &middle(&name, most));
        }
    });
}
