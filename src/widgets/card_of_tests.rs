//! `card_of` (build168, s9): a card that is taken a step of what floats has the corner, the fill, the shadow and the one ring of that step, and no room of its own.

use super::*;
use crate::design::frame_check::{assert_frame, assert_room, themes, told};

#[test]
fn a_card_of_a_step_has_the_frame_of_the_step_and_no_room_of_its_own_in_every_scheme() {
    for (name, theme) in themes() {
        for (step_name, step) in [("step 1", design::POP), ("step 2", design::CARD), ("step 3", design::SHEET)] {
            let what = format!("{name}, {step_name}");
            let style = told(&mut card_of(theme, step));
            assert_frame(&style, &theme, step, &what);
            assert_room(&style, (0.0, 0.0, 0.0, 0.0), &what);
        }
    }
}
