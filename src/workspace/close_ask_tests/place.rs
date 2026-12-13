//! Where the card that asks about a closed tab hangs where the tabs are a list (`close_ask::beside_row`): beside the list, level with the row, and never over the row that it asks about
//! or, where the list leaves it room, over any row of the list. Pure facts: no window, no pane.

use super::super::close_ask::beside_row;
use crate::layout::Rect;

/// Whether two rects share some area (two that only touch at an edge do not).
fn overlap(a: Rect, b: Rect) -> bool {
    a.x < b.right() - 0.001 && b.x < a.right() - 0.001 && a.y < b.bottom() - 0.001 && b.y < a.bottom() - 0.001
}

/// The card's own box as the window lays it out from the point the model gives (`render_close_ask`): its middle is where the card hangs, and the window keeps it inside its margins.
fn card_of(at: (f32, f32), wide: f32, tall: f32, window: (f32, f32)) -> Rect {
    let margin = 8.0;
    let left = (at.0 - wide / 2.0).clamp(margin, (window.0 - wide - margin).max(margin));
    let top = at.1.clamp(margin, (window.1 - tall).max(margin));
    Rect::new(left, top, wide, tall)
}

#[test]
fn a_card_that_asks_about_a_row_of_the_list_never_lies_over_that_row() {
    let (wide, tall) = (320.0, 220.0);
    for at_right in [false, true] {
        for window in [(1320.0, 836.0), (900.0, 700.0), (760.0, 700.0), (640.0, 700.0)] {
            for list_wide in [180.0, 240.0, 300.0] {
                let list = Rect::new(if at_right { window.0 - list_wide } else { 0.0 }, 0.0, list_wide, window.1);
                for step in 0..20 {
                    let row = Rect::new(list.x + 8.0, 60.0 + step as f32 * 37.0, list_wide - 16.0, 34.0);
                    let at = beside_row(row, list, at_right, wide, window.0);
                    let card = card_of(at, wide, tall, window);
                    assert!(
                        !overlap(card, row),
                        "the card {card:?} lies over its row {row:?} (list {list:?} at the {}, window {window:?})",
                        if at_right { "right" } else { "left" }
                    );
                }
            }
        }
    }
}

#[test]
fn where_the_window_has_room_beside_the_list_the_card_stands_there_level_with_the_row() {
    let (wide, tall) = (320.0, 220.0);
    let window = (1320.0, 836.0);
    let row = Rect::new(8.0, 200.0, 224.0, 34.0);
    let left_list = Rect::new(0.0, 0.0, 240.0, window.1);
    let card = card_of(beside_row(row, left_list, false, wide, window.0), wide, tall, window);
    assert!(card.x >= left_list.right(), "a list at the left has the card at its right edge, not over its rows: {card:?}");
    assert_eq!(card.y, row.y, "level with the row's top");
    let right_list = Rect::new(window.0 - 240.0, 0.0, 240.0, window.1);
    let row = Rect::new(right_list.x + 8.0, 200.0, 224.0, 34.0);
    let card = card_of(beside_row(row, right_list, true, wide, window.0), wide, tall, window);
    assert!(card.right() <= right_list.x, "a list at the right has it at its left edge: {card:?}");
    assert_eq!(card.y, row.y);
}

#[test]
fn where_there_is_no_room_beside_the_list_the_card_hangs_just_under_the_row() {
    let (wide, tall) = (320.0, 220.0);
    let window = (420.0, 640.0);
    let list = Rect::new(0.0, 0.0, 300.0, window.1);
    let row = Rect::new(8.0, 120.0, 284.0, 34.0);
    let at = beside_row(row, list, false, wide, window.0);
    assert!(at.1 >= row.bottom(), "under the row and not over it: {at:?}");
    assert!(!overlap(card_of(at, wide, tall, window), row));
}
