//! Where the card of a side comes in a pane that leaves a free gutter at the right of the Thread's column (b4541): beside the column and over none of it, with the margin's room between
//! it and the column's end where the gutter has that much beyond the card's least, and over the column's end only where the pane has no gutter that holds a card. The rule is
//! arithmetic of the pane's width, so each case is a width; the column's end and the card's bounds are taken from the constants the window itself uses (`column_cap`, `CARD_LEAST`,
//! `CARD_MOST`, `MARGIN`), and no size is written here.

use super::layout::{CARD_LEAST, CARD_MOST, MARGIN, Place, SHEET_BELOW, place, stand};
use crate::chat_ui::column::{column_cap, take};
use crate::config::{SideCardState, ThreadWidth};

/// The pane's height as a roomy window has it; the width of the card does not depend on it.
const TALL: f32 = 800.0;

/// How wide the card comes in a pane `pane` points wide and where its left edge stands (the card's right edge is the pane's less the margin).
fn card_in(pane: f32) -> (f32, f32) {
    let Place::Card { width, .. } = place((pane, TALL), true) else { panic!("a pane of {pane} points has a card and not a sheet") };
    (width, pane - MARGIN - width)
}

/// Where the Thread's column ends in a pane `pane` points wide: it is centred and no wider than the step the settings chose.
fn column_end(pane: f32) -> f32 {
    (pane + column_cap().min(pane)) / 2.0
}

/// The pane whose gutter at the right of the column (the room between the column's end and the margin at the pane's edge) is `free` points.
fn pane_with_gutter(free: f32) -> f32 {
    column_cap() + 2.0 * (free + MARGIN)
}

/// The narrowest pane that has a gutter at the right of the column for a card of its least width and the margin at its edge.
fn gutter_from() -> f32 {
    pane_with_gutter(CARD_LEAST)
}

#[test]
fn a_pane_with_a_gutter_for_the_card_has_it_beside_the_column_and_over_none_of_it() {
    for pane in [gutter_from(), gutter_from() + 1.0, gutter_from() + 150.0, 1700.0, 2400.0, 5000.0] {
        let (width, left) = card_in(pane);
        assert!(left >= column_end(pane) - 0.01, "in a pane of {pane} the card begins at {left} and the column ends at {}", column_end(pane));
        assert!((CARD_LEAST..=CARD_MOST).contains(&width), "in a pane of {pane} the card is {width} wide, between its least and its most");
    }
}

#[test]
fn a_gutter_that_is_less_than_the_most_is_filled_but_for_the_margin_and_a_wider_one_leaves_the_card_its_most_at_the_edge() {
    let pane = pane_with_gutter(CARD_LEAST + 2.0 * MARGIN);
    let (width, left) = card_in(pane);
    assert!((left - column_end(pane) - MARGIN).abs() < 0.01, "the gutter of {pane} points is filled but for the margin: the card begins at {left}, the margin past where the column ends at {}", column_end(pane));
    assert!(width > CARD_LEAST && width < CARD_MOST, "and is between the least and the most: {width}");
    let pane = 5000.0;
    let (width, left) = card_in(pane);
    assert_eq!(width, CARD_MOST, "a pane with more room than the most has the most");
    assert!(left > column_end(pane) + MARGIN, "and leaves more than the margin between the column and the card");
}

#[test]
fn a_gutter_that_has_less_than_the_margin_beyond_the_least_gives_the_card_its_least_and_what_is_left_stands_between() {
    for beyond in [0.0, MARGIN / 2.0, MARGIN - 1.0] {
        let pane = pane_with_gutter(CARD_LEAST + beyond);
        let (width, left) = card_in(pane);
        assert_eq!(width, CARD_LEAST, "a gutter with {beyond} points beyond the least has a card of the least");
        assert!((left - column_end(pane) - beyond).abs() < 0.01, "and the {beyond} points stand between the column's end ({}) and the card's left edge ({left})", column_end(pane));
    }
}

#[test]
fn a_pane_without_a_gutter_that_holds_a_card_has_it_lie_over_the_end_of_the_column_as_it_did() {
    for pane in [SHEET_BELOW, 700.0, 1000.0, 1300.0, gutter_from() - 1.0] {
        let (width, left) = card_in(pane);
        assert!(left < column_end(pane), "in a pane of {pane} there is no gutter, so the card begins at {left} over the column that ends at {}", column_end(pane));
        assert!((CARD_LEAST..=CARD_MOST).contains(&width), "and is as wide as a card is, between its least and its most: {width}");
    }
    let (widest, _) = card_in(gutter_from() - 1.0);
    assert_eq!(widest, CARD_MOST, "a pane that is only a point short of the gutter has the widest card, as it has had");
}

#[test]
fn a_pane_under_the_sheet_line_has_a_sheet_and_no_card_whatever_the_column_is() {
    assert!(matches!(place((SHEET_BELOW - 1.0, TALL), true), Place::Sheet { .. }));
    take(ThreadWidth::Narrow, false);
    assert!(matches!(place((SHEET_BELOW - 1.0, TALL), true), Place::Sheet { .. }));
    take(ThreadWidth::Normal, false);
}

#[test]
fn the_width_that_the_person_gave_the_card_stays_where_the_card_has_a_gutter() {
    let pane = 1700.0;
    let (first, _) = card_in(pane);
    for own in [CARD_LEAST + 7.0, CARD_MOST + 60.0] {
        let made = SideCardState { width: Some(own), ..SideCardState::default() };
        let Place::Card { width, .. } = stand(place((pane, TALL), true), (pane, TALL), Some(&made), (first, 300.0)).place else { panic!("a card") };
        assert_eq!(width, own, "the width that a hand made is the card's, whatever the gutter was");
    }
    let Place::Card { width, .. } = stand(place((pane, TALL), true), (pane, TALL), None, (first, 300.0)).place else { panic!("a card") };
    assert_eq!(width, first, "a card that no hand took has the width that it comes with");
}

#[test]
fn a_narrower_column_leaves_a_gutter_to_a_narrower_pane_and_a_column_with_no_cap_leaves_none() {
    let normal = gutter_from();
    take(ThreadWidth::Narrow, false);
    let pane = gutter_from();
    assert!(pane < normal, "the narrow step's gutter begins in a narrower pane ({pane}) than the normal step's ({normal})");
    let (_, left) = card_in(pane);
    assert!(left >= column_end(pane) - 0.01, "the card is beside the narrow column: it begins at {left}, the column ends at {}", column_end(pane));
    take(ThreadWidth::Wide, false);
    for pane in [900.0, 1700.0, 5000.0] {
        let (_, left) = card_in(pane);
        assert!(left < column_end(pane), "a column as wide as the pane leaves no gutter: the card begins at {left} in a pane of {pane}");
    }
    take(ThreadWidth::Normal, false);
}
