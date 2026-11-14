//! What the one row is given of a bar (`one_row`): the room the text has between the `+` at its left and the chips at its right, and where the card is not
//! a row at all. The pane's own numbers (the column's margin, what the card keeps at each side of its controls) are the bar's, as `slots::tests` has them.

use super::super::{COLUMN, S4, field};
use super::*;

/// The bar's width in a pane that is `pane` wide: the margin of the column on both sides, at most the column, and what the card keeps at each
/// side of its controls.
fn bar_in(pane: f32) -> f32 {
    (pane - 2.0 * S4).min(COLUMN) - 2.0 * field::SIDE_CONTROLS
}

/// The controls of a Thread at rest: the `+`, the model as long as an agent's usually is, the voice and the send.
fn at_rest() -> Vec<Item> {
    [(Slot::Attach, HEIGHT), (Slot::Model, 130.0), (Slot::Voice, HEIGHT), (Slot::Send, HEIGHT)].into_iter().map(|(slot, width)| Item { slot, width }).collect()
}

/// The same with the chips that are there only where a Thread differs from the usual: the mode, the sandbox and how it asks, and the ring.
fn five_settings() -> Vec<Item> {
    [
        (Slot::Attach, HEIGHT),
        (Slot::Model, 200.0),
        (Slot::Mode, 100.0),
        (Slot::Other(0), 136.0),
        (Slot::Other(1), 126.0),
        (Slot::More, MORE),
        (Slot::Ring, HEIGHT),
        (Slot::Voice, HEIGHT),
        (Slot::Send, HEIGHT),
    ]
    .into_iter()
    .map(|(slot, width)| Item { slot, width })
    .collect()
}

#[test]
fn a_thread_at_rest_is_a_row_in_a_pane_of_700_and_the_text_has_all_that_the_controls_leave() {
    let row = one_row(bar_in(700.0), &at_rest(), None);
    assert!(row.fits, "{row:?}");
    // The bar is 652 wide: the `+`, the 4 that it stands in from the bar's room (so that it is 12 in from the card's edge) and its gap are 36, the chips take
    // the model, the voice and the send with 4 between them and 4 before them.
    assert_eq!(row.text, bar_in(700.0) - (field::PLUS_INSET + HEIGHT + GAP) - (GAP + 130.0 + GAP + HEIGHT + GAP + HEIGHT));
    assert!(row.text > 400.0, "the text has most of the row: {}", row.text);
    assert_eq!(row.plan.rows, vec![vec![Slot::Attach, Slot::Model, Slot::Voice, Slot::Send]], "the controls stand in the order of the bar, the `+` the first of them: it is at the left of the text and the rest are at its right");
}

#[test]
fn the_card_is_stacked_where_the_text_would_have_less_than_its_least_and_a_row_from_the_pane_that_gives_it_that() {
    let items = at_rest();
    let text_in = |pane: f32| one_row(bar_in(pane), &items, None);
    // The text has `TEXT_LEAST` from the bar of 394 on (a pane of 442 with the margins of 16; 440 before the `+` stood 12 in from the card's edge, 4 more than the
    // bar's room gives it): the model is 130 here, a longer name is later.
    assert!(!text_in(410.0).fits, "a pane of 410 leaves the text {} points", text_in(410.0).text);
    assert!(!text_in(440.0).fits && text_in(444.0).fits, "a pane of 440 leaves the text {} points and one of 444 {}", text_in(440.0).text, text_in(444.0).text);
    assert!(!text_in(300.0).fits, "a pane of 300 is no row");
    // The edge is whole: the least that is given is in the row, a point less is not.
    let wanted = field::TEXT_LEAST + field::PLUS_INSET + HEIGHT + GAP + GAP + 130.0 + GAP + HEIGHT + GAP + HEIGHT;
    assert!(one_row(wanted, &items, None).fits, "the room that the least needs is a row");
    assert!(!one_row(wanted - 1.0, &items, None).fits, "a point less is not");
    // A model with a longer name asks for a wider pane.
    let long: Vec<Item> = items.iter().map(|item| if item.slot == Slot::Model { Item { slot: Slot::Model, width: 190.0 } } else { *item }).collect();
    assert!(!one_row(bar_in(440.0), &long, None).fits && one_row(bar_in(520.0), &long, None).fits);
}

#[test]
fn a_chip_that_would_go_behind_the_overflow_to_give_the_text_its_room_makes_the_card_stacked_so_that_the_bar_keeps_what_it_showed() {
    let items = five_settings();
    // The stacked card's bar shows all of the five settings in a pane of 860 (the bar is 764), so the one row, which cannot leave the text 160
    // with them, is not a row: nothing is hidden for the text.
    let stacked = plan_with_bare(bar_in(860.0), &items, None);
    assert_eq!(stacked.behind, vec![], "the stacked bar has room for all of it");
    let row = one_row(bar_in(860.0), &items, None);
    assert!(!row.fits, "the chips stand behind the overflow in the row and not in the card: {row:?}");
    assert!(!row.plan.behind.is_empty(), "this is what the row would have hidden");
    // Where the stacked bar hides the same, the row loses nothing that the card had, and the text has what the chips leave.
    let few: Vec<Item> = [(Slot::Attach, HEIGHT), (Slot::Model, 200.0), (Slot::Ring, HEIGHT), (Slot::Voice, HEIGHT), (Slot::Send, HEIGHT)]
        .into_iter()
        .map(|(slot, width)| Item { slot, width })
        .collect();
    let fewer = one_row(bar_in(860.0), &few, None);
    assert!(fewer.fits, "a model, the ring, the voice and the send leave the text room: {fewer:?}");
}

#[test]
fn a_pane_where_the_stacked_bar_already_hides_chips_is_stacked_too_for_the_row_would_hide_more_of_them() {
    // In a pane of 460 the stacked bar already has some of the five settings behind its overflow; the row has more of them there.
    let items = five_settings();
    let stacked = plan_with_bare(bar_in(460.0), &items, None);
    let row = one_row(bar_in(460.0), &items, None);
    assert!(!stacked.behind.is_empty(), "the stacked bar of 460 has something behind its overflow: {stacked:?}");
    assert!(!row.fits, "but the row has more behind it still: {row:?}");
    assert!(row.plan.behind.len() > stacked.behind.len());
}

#[test]
fn a_thread_that_cannot_attach_has_no_plus_and_the_text_begins_at_the_edge() {
    let no_plus: Vec<Item> = at_rest().into_iter().filter(|item| item.slot != Slot::Attach).collect();
    let (with, without) = (one_row(bar_in(700.0), &at_rest(), None), one_row(bar_in(700.0), &no_plus, None));
    assert_eq!(without.plan.rows, vec![vec![Slot::Model, Slot::Voice, Slot::Send]], "no `+` among the controls");
    assert_eq!(without.text - with.text, field::PLUS_INSET + HEIGHT + GAP, "the room that the `+` had, with the 4 that it stands in and the gap after it, is the text's");
}

#[test]
fn a_bar_with_no_width_and_no_controls_is_no_row_and_makes_no_number_that_is_not_one() {
    for width in [0.0f32, 1.0, f32::MIN_POSITIVE, 5.0] {
        let row = one_row(width, &[], None);
        assert!(!row.fits && row.text.is_finite(), "{width}: {row:?}");
        let alone = one_row(width, &at_rest(), None);
        assert!(!alone.fits && alone.text.is_finite(), "{width}: {alone:?}");
    }
}
