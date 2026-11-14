//! The hand the pointer wears over the rail: open on the glass, where a press takes the rail along the edge, closed while it is being taken,
//! and the pointing one on a tile, which a press picks.

use super::*;

#[test]
fn the_glass_wears_an_open_hand_and_a_tile_keeps_its_pointing_one() {
    assert_eq!(hand(false, false), Hand::Open, "the glass between and round the tiles: a press there takes the rail");
    assert_eq!(hand(true, false), Hand::Pointing, "a tile: a press there picks it");
}

#[test]
fn a_rail_that_is_being_carried_wears_a_closed_hand_wherever_the_pointer_is() {
    assert_eq!(hand(false, true), Hand::Closed, "the glass, while it is carried");
    // A press that began on a tile and then moved is the rail's: the click it would have been is not one (`Shell::dragged_just_now`).
    assert_eq!(hand(true, true), Hand::Closed, "a tile that the press began on");
}

#[test]
fn the_shell_says_when_a_hand_takes_the_rail_and_when_it_lets_go_and_hears_whether_that_changed_anything() {
    set_carried(false);
    assert!(!carried(), "a rail is not carried until a hand moves it");
    assert!(set_carried(true), "the first word that it is carried is news");
    assert!(carried());
    assert!(!set_carried(true), "the same word again is not");
    assert!(set_carried(false), "and letting go is");
    assert!(!carried());
}
