//! The sentences of `says` for the arranging verbs that came after the first seven: each is made from facts, so each must carry the ones it is about (the panes, the sides) and none may be left with a hole in it, and the
//! two ways of a yes-or-no verb (float or dock, pin or unpin, one tab moved back or forward) say different things.

use super::*;
use crate::wire::Edge;

/// A sentence names the facts it is about and has no hole left in it.
fn check(said: impl AsRef<str>, facts: &[&str]) {
    let said = said.as_ref();
    assert!(!said.contains(['{', '}']), "a hole is left in: {said}");
    assert!(!said.is_empty() && !said.ends_with('.'), "a sentence of the command line is plain words without a full stop: {said}");
    for fact in facts {
        assert!(said.contains(fact), "`{fact}` is missing from: {said}");
    }
}

#[test]
fn every_sentence_for_the_new_verbs_names_the_panes_and_the_sides_it_is_about_and_has_no_hole_left() {
    let pane = 4711;
    check(says::panes_equalized(pane), &["4711"]);
    check(says::nothing_to_equalize(pane), &["4711"]);
    check(says::is_parked(pane), &["4711"]);
    check(says::parked_already(pane), &["4711"]);
    check(says::the_browser_stays_in_its_tab(pane), &["4711", "Browser"]);
    check(says::could_not_park(pane), &["4711"]);
    check(says::cannot_float(pane), &["4711", "three"]);
    check(says::floats_already(pane), &["4711"]);
    check(says::is_tiled_already(pane), &["4711"]);
    check(says::is_floating(pane), &["4711"]);
    check(says::is_docked(pane), &["4711"]);
    for back in [true, false] {
        check(says::tab_stays(pane, back), &["4711"]);
        check(says::tab_moved(pane, back), &["4711"]);
        check(says::could_not_float(pane, back), &["4711"]);
    }
    for pinned in [true, false] {
        check(says::pin_is_so_already(pane, pinned), &["4711"]);
        check(says::pin_is_now(pane, pinned), &["4711"]);
    }
    check(says::UNPIN_IS_ASKED_FIRST, &["Ask first"]);
    check(says::THE_CLOSED_TAB_COMES_BACK, &[]);
    check(says::THE_CLOSED_TAB_COULD_NOT_COME_BACK, &[]);
    check(says::not_among_the_panes_to_step_to(pane), &["4711"]);
    check(says::no_other_pane_to_go_to(pane), &["4711"]);
    for edge in [Edge::Left, Edge::Right, Edge::Up, Edge::Down] {
        check(says::no_pane_lies_there(pane, edge), &["4711", says::where_it_stands(edge)]);
    }
}

#[test]
fn the_two_ways_of_a_verb_that_goes_one_of_two_ways_are_not_said_alike() {
    for pair in [
        [says::tab_stays(7, true), says::tab_stays(7, false)],
        [says::tab_moved(7, true), says::tab_moved(7, false)],
        [says::pin_is_so_already(7, true), says::pin_is_so_already(7, false)],
        [says::pin_is_now(7, true), says::pin_is_now(7, false)],
        [says::could_not_float(7, true), says::could_not_float(7, false)],
    ] {
        assert_ne!(pair[0], pair[1], "the two ways say the same: {pair:?}");
    }
}
