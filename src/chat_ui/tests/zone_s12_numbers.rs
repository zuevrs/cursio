//! The numbers of the rows of the Thread that Cursor's own code sets (the zone of the rows: the box of what a person said, the room under a list, the row of a tool and the
//! small print), one test for each. What is pinned is the number and how the others hang on it, so that one of them cannot move alone; what the window draws of them is read from
//! the boxes in `window_tests/zone_s12_numbers.rs`, and where each gap may stand in the drawing is `thread_set.rs`.

use super::*;
use code_blocks::{SharedBlock, SharedBullet, gap_between};

#[test]
fn the_box_of_what_a_person_said_has_a_corner_of_twelve_and_the_corner_of_a_card_stays_ten() {
    assert_eq!(USER_RADIUS, 12.0, "the corner of the surface that holds the conversation's own words");
    assert_eq!(design::R_CONTROL, 10.0, "the corner of every card is not moved by the Thread's own");
    assert_eq!(CARD, 10.0, "nor is the Thread's own name for it");
    assert_eq!(crate::look_rules::USER_CORNER, USER_RADIUS, "the lint of the corners knows the same 12 that the Thread has, by the name that the call gives it");
    const { assert!(USER_RADIUS > CARD, "what a person said is rounder than the cards of the agent's work") };
}

#[test]
fn the_room_under_a_list_is_eighteen_and_every_other_room_of_an_answer_is_what_it_was() {
    assert_eq!(LIST_AFTER, 18.0, "the room that a list leaves under its last item");
    assert_eq!((LIST_BEFORE, LIST_GAP, HEADING_AFTER, BLOCK_GAP), (8.0, 8.0, 4.0, 16.0), "the rooms that stood already");
    const { assert!(BLOCK_GAP < LIST_AFTER && LIST_AFTER < HEADING_BEFORE, "a list closes a little further off than a block ends, and a heading still stands further") };

    let bullets: std::sync::Arc<[SharedBullet]> = std::sync::Arc::from(vec![SharedBullet { depth: 0, marker: "-".into(), text: "one".into() }]);
    let (list, words) = (SharedBlock::List(bullets), SharedBlock::Prose("words".into()));
    assert_eq!(gap_between(&list, &words), 18.0, "the paragraph after the last item of a list stands 18 under it");
    assert_eq!(gap_between(&words, &words), 16.0, "a paragraph under a paragraph is a block gap, as it was");
    assert_eq!(gap_between(&words, &list), 8.0, "the list under the paragraph that brings it in is as near as it was");
    assert_eq!(gap_between(&SharedBlock::Heading(2, "A heading".into()), &list), 4.0, "and the first block under a heading is where it was");
    assert_eq!(gap_between(&list, &SharedBlock::Heading(2, "A heading".into())), HEADING_BEFORE, "a heading keeps its own room over what it follows, a list or not");
}
