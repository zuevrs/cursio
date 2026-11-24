//! The room that the head of the first card keeps clear at its left in a window in one row, where the buttons come as a pill (`chrome_pill::head_padding`): the pill's own capsules, and the
//! list's own button that puts the list away, which stands in the head of the list where the window's own buttons are and is still on its way out of that place while the list goes and the
//! card slides in. A window that draws no buttons of its own has no capsule for them and its pill ends sooner: that is the host's fact, and the room that the list's button needs is the same.

use super::chrome_pill;
use super::left_room_for;
use crate::design;
use crate::sidebar::reveal::{self, LightsSize};

#[test]
fn the_head_leaves_the_room_that_the_lists_button_needs_whether_the_pill_has_a_capsule_for_the_window_buttons_or_not() {
    let (own, margin, edge) = (14.0_f32, 8.0_f32, 1.0_f32);
    for scale in [0.8_f32, 1.0, 1.5] {
        // Where the list's button ends: the room that the list's head keeps at its left for the window's buttons, and the button after it.
        let button = left_room_for(false, false, scale) + design::rhythm::CONTROL;
        for (what, lights) in [("a pill with a capsule for the window's buttons", Some(LightsSize::USUAL.capsule())), ("a pill with none", None)] {
            for buttons in [1, 2] {
                let pill = reveal::shape(scale, buttons, lights);
                let begins = margin + edge / scale + chrome_pill::head_padding(pill.right, scale, own, margin, edge);
                assert!(
                    begins >= button + chrome_pill::HEAD_CLEARANCE - 1e-3,
                    "{what}, {buttons} buttons, scale {scale}: the name begins at {begins} and the list's button ends at {button}"
                );
            }
        }
    }
}
