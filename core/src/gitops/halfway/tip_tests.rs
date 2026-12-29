//! `tip_of` finds the branch that a switch goes to in the list of branches, so a branch whose tip has a mark in its words (the characters that the listing
//! ends a field and a record with) is found like any other: a switch to it that stopped halfway is told as that, and not as the plain refusal.

use super::*;
use crate::gitops::tests::Place;

#[test]
fn a_branch_whose_tip_has_a_mark_in_its_words_is_found_for_a_switch_that_stopped_halfway() {
    let Some(place) = Place::new("tip_marks") else { return };
    let repo = place.repo("p");
    place.write(&repo, "a.txt", "base\n");
    place.save(&repo, "Start");
    for (name, mark) in [("unit-mark", '\u{1f}'), ("record-mark", '\u{1e}')] {
        place.git(&repo, &["checkout", "-q", "-b", name]);
        place.write(&repo, &format!("{name}.txt"), "x\n");
        let tip = place.save(&repo, &format!("Fix{mark}the{mark}parser"));
        place.git(&repo, &["checkout", "-q", "main"]);
        assert_eq!(tip_of(&repo, name).unwrap(), Some((name.to_string(), tip)), "{name}");
    }
}
