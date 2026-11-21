//! The numbers of the rows of the Thread that Cursor's own code sets (the zone of the rows: the box of what a person said, the room under a list, the row of a tool and the
//! small print), one test for each. What is pinned is the number and how the others hang on it, so that one of them cannot move alone; what the window draws of them is read from
//! the boxes in `window_tests/zone_s12_numbers.rs`, and where each gap may stand in the drawing is `thread_set.rs`.

use super::*;

#[test]
fn the_box_of_what_a_person_said_has_a_corner_of_twelve_and_the_corner_of_a_card_stays_ten() {
    assert_eq!(USER_RADIUS, 12.0, "the corner of the surface that holds the conversation's own words");
    assert_eq!(design::R_CONTROL, 10.0, "the corner of every card is not moved by the Thread's own");
    assert_eq!(CARD, 10.0, "nor is the Thread's own name for it");
    assert_eq!(crate::look_rules::USER_CORNER, USER_RADIUS, "the lint of the corners knows the same 12 that the Thread has, by the name that the call gives it");
    const { assert!(USER_RADIUS > CARD, "what a person said is rounder than the cards of the agent's work") };
}
