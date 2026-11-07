//! The line that says the agent is starting, as data, with no window (b50): which place says it (the empty room, a card that covers the room, or
//! the pill over the field) and the words, which are one. `window_tests::start_line_anew` draws each of them.

use crate::chat_states::{field_wants_middle, pill_says_start};
use crate::chat_ui::cards::starting_words;

#[test]
fn the_pill_says_the_start_only_where_neither_the_room_nor_a_state_does() {
    // What the room asked for in the frame is (covered, wants_middle).
    assert!(pill_says_start(false, false), "a Thread that began anew: no card over the room, and the field at the foot");
    assert!(!pill_says_start(false, true), "the field stands in the middle: the room says it");
    assert!(!pill_says_start(true, false), "a card covers the room and says what is going on");
    assert!(!pill_says_start(true, true), "a card covers the room");
}

#[test]
fn a_thread_that_is_starting_with_nothing_said_has_one_line_of_the_start_and_never_two() {
    // Every way that the rule of the field's place comes out for a Thread whose agent is not up and in which nothing was said (`starting`, and
    // not `plain_fresh`, which needs the agent up): the line of the room needs the field in the middle, the pill needs it not to be there.
    for covered in [false, true] {
        for anew in [false, true] {
            let wants_middle = field_wants_middle(false, true, covered, anew, false);
            let room_says = !covered && wants_middle;
            let pill_says = pill_says_start(covered, wants_middle);
            assert!(!(room_says && pill_says), "covered {covered}, anew {anew}: two lines of the same start");
            assert_eq!(room_says || pill_says, !covered, "covered {covered}, anew {anew}: one line, unless a card is there to say it");
        }
    }
}

#[test]
fn the_words_of_the_start_are_one_for_every_place_that_draws_them() {
    assert_eq!(starting_words("omp"), "Starting omp\u{2026}");
    assert_eq!(starting_words("Claude Code"), "Starting Claude Code\u{2026}");
    assert_eq!(starting_words(""), "Starting the agent\u{2026}");
}
