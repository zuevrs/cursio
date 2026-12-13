//! How the buttons of the card of a Thread that did not open stand: in the line of the card, or, where they take two lines, evenly, so that no button is alone on the second (`ways_line`).

use super::*;
use crate::controls::choice_shape::lines_of;

/// How many buttons stand on each line of `widths` wrapped in `line`.
fn sizes(widths: &[f32], line: f32) -> Vec<usize> {
    let mut sizes: Vec<usize> = Vec::new();
    let mut used = 0.0_f32;
    for width in widths {
        match sizes.last_mut() {
            Some(size) if used + S2 + width <= line => {
                *size += 1;
                used += S2 + width;
            }
            _ => {
                sizes.push(1);
                used = *width;
            }
        }
    }
    sizes
}

#[test]
fn four_buttons_that_the_card_would_wrap_as_three_and_one_stand_two_and_two() {
    // `Try again`, `New Thread`, `Open in Terminal` and `Close tab`, as wide as the words and the padding of the buttons make them: a little more than the card holds in a line.
    let widths = [92.0, 100.0, 132.0, 88.0];
    let room = CARD_MOST - 2.0 * S4;
    assert_eq!(sizes(&widths, room), [3, 1], "the card's own line leaves the last button alone");
    assert_eq!(sizes(&widths, ways_line(&widths)), [2, 2]);
}

#[test]
fn buttons_that_fit_one_line_are_given_the_room_of_the_card_and_never_a_line_that_is_too_short_for_them() {
    let room = CARD_MOST - 2.0 * S4;
    assert_eq!(ways_line(&[92.0, 100.0]), room);
    assert_eq!(ways_line(&[]), room);
    for widths in [vec![92.0, 100.0, 132.0, 88.0], vec![80.0; 5], vec![120.0, 70.0, 70.0, 140.0, 90.0]] {
        let line = ways_line(&widths);
        assert!(line <= room, "{widths:?}: {line} is wider than the card");
        assert_eq!(lines_of(&widths, S2, line), lines_of(&widths, S2, room), "{widths:?}: the lines that the card has are the lines that are kept");
    }
}
