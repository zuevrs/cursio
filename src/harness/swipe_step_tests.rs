//! The step `swipepx` and the system's scroll direction (fix434 turns the content's way back to the fingers' in the window; the step has to hand the window the CONTENT's way, as the system does).
//! The Mac mini that runs the suite has natural scrolling OFF (`com.apple.swipescrolldirection` 0), where the content goes the other way from the fingers: the three scripts that swipe
//! (`tabs_hide_gui`, `schemes_swipe_walk_gui`, `tabs_side_gui`) were green until fix434 and every swipe of them was read backwards after it, on that Mac and on no other.

use super::swipe_across;
use crate::sidebar::swipe::fingers_dx;

#[test]
fn a_swipe_step_hands_the_window_the_way_of_the_content_so_that_the_window_reads_the_fingers_the_script_gave_whatever_the_system_says() {
    for natural in [true, false] {
        for fingers in [150.0_f32, 84.0, 6.0, -31.0, -150.0, 0.0] {
            let handed = swipe_across(fingers, natural);
            assert_eq!(
                fingers_dx(handed, natural),
                fingers,
                "natural scrolling {natural}: the step gave the window {handed} for fingers that go {fingers}, which the window reads as {}",
                fingers_dx(handed, natural)
            );
        }
    }
}

#[test]
fn where_natural_scrolling_is_off_a_swipe_step_hands_the_window_the_other_sign_and_where_it_is_on_the_same_one() {
    assert_eq!(swipe_across(40.0, true), 40.0, "natural scrolling: the content follows the fingers");
    assert_eq!(swipe_across(40.0, false), -40.0, "natural scrolling off: the content goes the other way, and so the step's points");
    assert_eq!(swipe_across(-40.0, false), 40.0);
}
