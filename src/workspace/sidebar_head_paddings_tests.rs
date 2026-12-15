//! How the paddings of the head of a column at the right edge of a Windows window give way to the window's own buttons (`head_paddings`): where the column has room for the buttons of its head beside
//! them the paddings are the usual ones, and where it has not, no button of the head stands under the window's own. The window with the real column and the real buttons is `head_row_tests`.

use super::*;

/// What the window's own three buttons take at the right end of the top row, as wide as the ones of a Windows window are.
const CAPTION: f32 = 138.0;

/// What the two buttons of the head, the search and the one that puts the list away, take side by side.
fn buttons() -> f32 {
    2.0 * design::rhythm::CONTROL
}

#[test]
fn a_column_with_room_for_its_buttons_beside_the_windows_own_keeps_the_usual_paddings() {
    for caption in [0.0, CAPTION] {
        let enough = caption + buttons() + 2.0 * HEAD_RIGHT;
        for width in [enough, enough + 1.0, crate::sidebar::WIDTH, crate::sidebar::MOST] {
            assert_eq!(head_paddings(width, caption, buttons()), (HEAD_RIGHT, HEAD_RIGHT + caption), "a column {width} wide, the window's buttons {caption} wide");
        }
    }
}

#[test]
fn a_column_without_that_room_gives_up_its_paddings_before_a_button_of_its_head_stands_under_the_windows_own() {
    let least = CAPTION + buttons();
    let mut width = least;
    while width < least + 2.0 * HEAD_RIGHT {
        let (left, right) = head_paddings(width, CAPTION, buttons());
        assert!(right >= CAPTION, "the window's own buttons keep their room in a column {width} wide: {right}");
        assert!(width - left - right >= buttons() - 1e-3, "both buttons of the head stand in what is left of the row, clear of the window's own: a column {width} wide, paddings {left} and {right}");
        assert!(left <= HEAD_RIGHT && right <= HEAD_RIGHT + CAPTION, "no padding is wider than the usual one: a column {width} wide");
        width += 1.0;
    }
}

#[test]
fn a_column_too_narrow_even_for_that_keeps_only_the_room_of_the_windows_own_buttons() {
    assert_eq!(head_paddings(CAPTION + buttons() - 10.0, CAPTION, buttons()), (0.0, CAPTION));
}
