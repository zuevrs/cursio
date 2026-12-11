//! A pane that gave up for want of room (`give_up`) keeps no frame going: what the foot of the list did in the last frame that drew the list is forgotten with the place it stood at.
//! What a window does with it, frame by frame, is `window_tests/ask_card_small_pane.rs`.

use super::*;

#[test]
fn a_move_of_the_foot_that_stood_when_the_pane_gave_up_is_forgotten_with_the_place_it_was_measured_at() {
    let marks = Marks::default();
    // The pane shrank in the frame that was laid out for it: the foot of the list went from 760 to 60 and a move of that was left for the next frame to take into the room.
    marks.card.set(60.0);
    marks.shift.set(-700.0);
    marks.forget_the_foot();
    assert_eq!(marks.foot_shift(), 0.0, "no frame is left to be asked for by the canvas of the pane");
    assert_eq!(marks.card.get(), 0.0, "and the pane that is wide again measures no move from a place that it had before it gave up");
}
