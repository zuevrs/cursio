//! Where the card stands sideways (`place::left_edge`): inside the pane at every width from 300 points to 1200 and with its track inside the
//! composer's field, beside the first menu where the pane has room for it, and over the menu's rows where it has not (r86: the card of Claude
//! in a pane of 480 stood 21 points over the pane's right edge, because the rule was the window's edge and the window is wider than the pane).

use crate::chat_ui::effort_card::paint::{CARD_PAD, CARD_W};
use crate::chat_ui::effort_card::place::{FIELD_INSET, left_edge};

/// How far a list stands from the first menu.
const GAP: f32 = 2.0;
/// The first menu is as wide as it is, and its left edge stands this far in from the pane's: the model's chip, which it opens over, comes
/// after the field's margin and the button that attaches a file (the footer script of r86 had it at 81 in a pane that began at 25).
const MENU_W: f32 = 264.0;
const MENU_IN: f32 = 56.0;

/// Where the card stands in a pane of `width` that begins at `left`, with the menu at its usual place.
fn stand(left: f32, width: f32) -> f32 {
    let menu = (left + MENU_IN, left + MENU_IN + MENU_W);
    left_edge(menu, (left, left + width), CARD_W, GAP, FIELD_INSET)
}

/// The lefts that panes have in a window: alone in it, after a rail, after a panel and a rail, and the right half of a wide window.
const LEFTS: [f32; 5] = [0.0, 25.0, 240.0, 613.0, 1024.0];

#[test]
fn the_card_is_inside_the_pane_and_its_track_inside_the_field_at_every_width_from_300_to_1200() {
    for left in LEFTS {
        for width in 300..=1200 {
            let (width, right) = (width as f32, left + width as f32);
            let at = stand(left, width);
            assert!(at >= left && at + CARD_W <= right, "left {left}, width {width}: the card [{at}, {}] is inside the pane [{left}, {right}]", at + CARD_W);
            // The field stands `FIELD_INSET` in from the pane's edges, and the track stands `CARD_PAD` in from the card's: its first stop and its
            // last (the zones of a press are named `chat-setting-effort-*` and the lint of the footer holds them to the field) are inside it.
            let (first, last) = (at + CARD_PAD, at + CARD_W - CARD_PAD);
            assert!(
                first >= left + FIELD_INSET && last <= right - FIELD_INSET,
                "left {left}, width {width}: the track [{first}, {last}] is inside the field [{}, {}]",
                left + FIELD_INSET,
                right - FIELD_INSET
            );
        }
    }
}

#[test]
fn the_card_is_beside_the_menu_where_the_pane_has_room_for_it_and_over_its_rows_where_it_has_not() {
    for left in LEFTS {
        for width in 300..=1200 {
            let (width, right) = (width as f32, left + width as f32);
            let at = stand(left, width);
            let menu_right = left + MENU_IN + MENU_W;
            let fits = menu_right + GAP + CARD_W + FIELD_INSET <= right;
            if fits {
                assert_eq!(at, menu_right + GAP, "left {left}, width {width}: with room it stands at the right of the menu, next to it");
            } else {
                // Over the rows: as far to the right as the pane lets it, its edge where the field's is (or, in a pane that is little wider than
                // it, in the middle of the pane), and it covers the menu's values and not the row's whole width at the widths that have room.
                let edge = FIELD_INSET.min(((width - CARD_W) / 2.0).max(0.0));
                assert!((at + CARD_W - (right - edge)).abs() < 1e-3, "left {left}, width {width}: without room it is flush with the pane's limit: {at}");
                assert!(at < menu_right + GAP, "left {left}, width {width}: and so it is over the menu and not beside it");
            }
        }
    }
}

#[test]
fn the_card_never_goes_back_as_the_pane_widens_and_never_jumps() {
    for left in LEFTS {
        let mut before = stand(left, 300.0);
        for width in 301..=1200 {
            let at = stand(left, width as f32);
            // A wider pane gives the card a place that is as far to the right or further, and by no more than the width that was added: it
            // is the pane's right edge that moves it, a point for each point, or it stays beside the menu.
            assert!(at >= before - 1e-3, "left {left}, width {width}: it did not go back ({before} to {at})");
            assert!(at - before <= 1.0 + 1e-3, "left {left}, width {width}: it did not jump ({before} to {at})");
            before = at;
        }
    }
}

#[test]
fn a_pane_a_little_wider_than_the_card_has_it_in_the_middle_and_a_narrower_one_keeps_its_left_edge() {
    assert_eq!(stand(0.0, 300.0), 6.0, "(300 - 288) / 2 at each side");
    assert_eq!(stand(25.0, 310.0), 25.0 + 11.0);
    assert_eq!(stand(0.0, 288.0), 0.0, "exactly as wide as the card: nothing to spare");
    assert_eq!(stand(100.0, 250.0), 100.0, "narrower than the card: no place is inside the pane, the pane's left edge is the nearest");
    assert_eq!(left_edge((0.0, 0.0), (50.0, 50.0), CARD_W, GAP, FIELD_INSET), 50.0, "a pane that has no width at all keeps the card at its edge");
}

#[test]
fn the_card_stands_at_the_left_of_the_menu_where_only_there_has_it_room() {
    // A menu far to the right in a wide pane (the chip of a pane that was made wide has it so): the right of the menu is the edge of the pane.
    let at = left_edge((600.0, 864.0), (0.0, 900.0), CARD_W, GAP, FIELD_INSET);
    assert_eq!(at, 600.0 - GAP - CARD_W, "beside the menu at its left, next to it");
    // And where it has room at neither side it is over the rows, flush with the pane's right limit.
    let over = left_edge((100.0, 364.0), (0.0, 480.0), CARD_W, GAP, FIELD_INSET);
    assert_eq!(over, 480.0 - FIELD_INSET - CARD_W);
}

#[test]
fn a_menu_that_stands_where_a_pane_of_any_left_has_it_gets_the_same_answer_relative_to_the_pane() {
    // Only the pane's own edges and the menu's are asked, so a window that is moved along does not change what the card does.
    for width in [300.0_f32, 360.0, 410.0, 480.0, 560.0, 640.0, 1200.0] {
        let base = stand(0.0, width);
        for left in LEFTS {
            assert!((stand(left, width) - left - base).abs() < 1e-3, "width {width}, left {left}");
        }
    }
}
