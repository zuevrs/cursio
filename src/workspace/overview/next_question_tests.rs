//! The step to the next question of the Board (`next_question`): where it goes from the card that the keys are on, what it does at the end of the questions, and what it does from a card that no
//! longer asks. The cards are made up as numbers in the order the keys walk them, so no window is opened.

use super::*;

/// Six cards in the order the keys walk them; the questions are on cards 1, 3 and 4.
const ORDER: [usize; 6] = [0, 1, 2, 3, 4, 5];

fn asks(ix: usize) -> bool {
    matches!(ix, 1 | 3 | 4)
}

#[test]
fn a_step_goes_to_the_next_card_that_asks_after_the_keys_card_and_the_one_before_it_goes_back() {
    assert_eq!(step(&ORDER, asks, 1, false), Step::To(3));
    assert_eq!(step(&ORDER, asks, 3, false), Step::To(4));
    assert_eq!(step(&ORDER, asks, 4, true), Step::To(3));
    assert_eq!(step(&ORDER, asks, 3, true), Step::To(1));
}

#[test]
fn a_step_does_not_go_round_and_says_it_is_at_the_end() {
    assert_eq!(step(&ORDER, asks, 4, false), Step::End, "the last question has none after it");
    assert_eq!(step(&ORDER, asks, 1, true), Step::End, "the first has none before it");
}

#[test]
fn the_keys_on_a_card_that_does_not_ask_start_from_the_first_question_or_the_last_going_back() {
    assert_eq!(step(&ORDER, asks, 0, false), Step::To(1), "a card that works is not a place in the questions");
    assert_eq!(step(&ORDER, asks, 5, false), Step::To(1), "the keys that are past every question begin again at the first: a card that was answered has left them");
    assert_eq!(step(&ORDER, asks, 5, true), Step::To(4));
    assert_eq!(step(&ORDER, asks, 99, false), Step::To(1), "a card that the Board does not show is on no place");
}

#[test]
fn a_question_that_was_answered_elsewhere_is_not_a_stop_any_more() {
    let answered_3 = |ix: usize| matches!(ix, 1 | 4);
    assert_eq!(step(&ORDER, answered_3, 1, false), Step::To(4), "the card that no longer asks is stepped over");
    // The keys were on the card that was answered: it is no question now, and the step is from the first one left.
    assert_eq!(step(&ORDER, answered_3, 3, false), Step::To(1));
}

#[test]
fn a_board_where_no_card_asks_has_nothing_to_step_to_and_one_question_is_its_own_end() {
    assert_eq!(step(&ORDER, |_| false, 2, false), Step::Nothing);
    assert_eq!(step(&[], asks, 0, false), Step::Nothing, "no card at all");
    assert_eq!(step(&[2, 3], asks, 3, false), Step::End, "the one question there is: after it, the end");
    assert_eq!(step(&[2, 3], asks, 2, false), Step::To(3));
}
