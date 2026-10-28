//! Where the page goes for a control that a door put the keyboard in, as numbers and without a window (fix118 s3): `bring::reach` against what the
//! frame before knew. The window of the page is 528 high and starts at 130, as in `lit_row_aim.rs`.

use super::*;
use bring::reach;
use lit_row::{Seen, Stand};

fn seen(most: f32) -> Seen {
    Seen { top: 130.0, height: 528.0, most, group: None }
}

#[test]
fn a_control_that_a_door_names_is_left_where_it_is_when_it_is_in_sight_and_centred_when_it_is_not() {
    let window = seen(1500.0);
    // A field of 36 that is drawn at 400 with the page not taken down: in the window of 130 to 658.
    assert_eq!(reach(window, 0.0, Stand { top: 400.0, height: 36.0 }), None);
    // The same field far down: the window is 528 high, the field 36, so it is put 246 under the top of the window.
    assert_eq!(reach(window, 0.0, Stand { top: 1200.0, height: 36.0 }), Some(130.0 + 246.0 - 1200.0));
    // A page that was taken down by 800 already shows it: nothing moves.
    assert_eq!(reach(window, -800.0, Stand { top: 1200.0, height: 36.0 }), None);
}

#[test]
fn a_control_that_a_door_names_is_never_taken_past_what_the_page_can_go() {
    assert_eq!(reach(seen(200.0), 0.0, Stand { top: 1200.0, height: 36.0 }), Some(-200.0));
    // A control over the start of the window of a page that is not taken down at all: the page stays at its start.
    assert_eq!(reach(seen(900.0), 0.0, Stand { top: 60.0, height: 36.0 }), Some(0.0));
}

#[test]
fn a_control_taller_than_the_window_is_taken_to_its_top() {
    // 700 high in a window of 528: it cannot be in sight whole, so its top is put at the top of the window.
    assert_eq!(reach(seen(1500.0), 0.0, Stand { top: 1000.0, height: 700.0 }), Some(130.0 - 1000.0));
}
