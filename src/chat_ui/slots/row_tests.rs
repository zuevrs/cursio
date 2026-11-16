//! What the one row is given of a bar (`one_row`) and what the stacked card's bar is (`stacked_forms`): the room the words have between the `+` at their left and the model's chip, the mic
//! and the send at their right, how much of the chip is said for that room, and where the card is not a row at all. The pane's own numbers (the column's margin, what the card keeps at
//! each side of its controls) are the bar's, as `slots::tests` has them. Rewritten for build305 (the owner's A910, way C: the model's chip is in the card's row): the row had the `+`,
//! the words, the mic and the send, and the model's chip was in the foot line under the card.

use super::super::{COLUMN, S4, field};
use super::*;

/// The bar's width in a pane that is `pane` wide: the margin of the column on both sides, at most the column, and what the card keeps at each
/// side of its controls.
fn bar_in(pane: f32) -> f32 {
    (pane - 2.0 * S4).min(COLUMN) - 2.0 * field::SIDE_CONTROLS
}

/// The controls of the card of a Thread at rest: the `+`, the model as long as an agent's usually is (a mark, a name and how much it thinks), the voice and the send.
fn at_rest() -> Vec<Item> {
    [(Slot::Attach, HEIGHT), (Slot::Model, 130.0), (Slot::Voice, HEIGHT), (Slot::Send, HEIGHT)].into_iter().map(|(slot, width)| Item { slot, width }).collect()
}

/// The same with a model whose name is as long as a gateway's (`deepseek-official Max`): a chip of 190 whole, 70 with its mark and its level, and 28 with its mark alone.
fn long_name() -> Vec<Item> {
    at_rest().into_iter().map(|item| if item.slot == Slot::Model { Item { slot: Slot::Model, width: 190.0 } } else { item }).collect()
}

const SHORTER: Short = Short { level: Some(70.0), mark: HEIGHT };

#[test]
fn a_thread_at_rest_is_a_row_in_a_pane_of_700_and_the_words_have_all_that_the_controls_leave() {
    let row = one_row(bar_in(700.0), &at_rest(), None);
    assert!(row.fits, "{row:?}");
    // The bar is 652 wide: the `+`, the 4 that it stands in from the bar's room (so that it is 12 in from the card's edge) and its gap are 36, and at the right the model, the voice and
    // the send take their widths with 4 before each.
    assert_eq!(row.text, bar_in(700.0) - (field::PLUS_INSET + HEIGHT + GAP) - (GAP + 130.0 + GAP + HEIGHT + GAP + HEIGHT));
    assert!(row.text > 400.0, "the words have most of the row: {}", row.text);
    assert_eq!(row.form, Form::Whole);
    assert_eq!(row.plan.rows, vec![vec![Slot::Attach, Slot::Model, Slot::Voice, Slot::Send]], "the `+` first, at the left of the words, and the model, the mic and the send at their right");
}

#[test]
fn the_chip_says_less_before_the_words_have_less_than_their_least_and_the_row_is_a_row_down_to_the_floor() {
    let items = long_name();
    let at = |pane: f32| one_row(bar_in(pane), &items, Some(SHORTER));
    // The whole chip (190) leaves the words their 160 from a bar of 454 (a pane of 502); the chip with its mark and its level (70) from a bar of 334 (a pane of 382); under that it is
    // its mark alone (28), and the words have their floor of 88 from a bar of 220 (a pane of 268).
    for (pane, form) in [(900.0, Form::Whole), (520.0, Form::Whole), (502.0, Form::Whole), (501.0, Form::Level), (400.0, Form::Level), (382.0, Form::Level), (381.0, Form::Mark), (300.0, Form::Mark), (290.0, Form::Mark)] {
        let row = at(pane);
        assert!(row.fits, "a pane of {pane} is a row: {row:?}");
        assert_eq!(row.form, form, "a pane of {pane}: {row:?}");
        assert_eq!(row.plan.rows, vec![vec![Slot::Attach, Slot::Model, Slot::Voice, Slot::Send]], "the controls of the row are the same whatever the chip says: a pane of {pane}");
        if form != Form::Mark {
            assert!(row.text >= field::TEXT_LEAST - EPS, "the words keep their least with the chip as it is: a pane of {pane}: {}", row.text);
        }
    }
    assert!(!at(267.0).fits && at(268.0).fits, "the floor of the words ({}) is the edge: {} at 267 and {} at 268", field::TEXT_FLOOR, at(267.0).text, at(268.0).text);
    // The edge of each form is whole: the room that a form needs gives it, a point less gives the next.
    let wanted = |model: f32| field::TEXT_LEAST + field::PLUS_INSET + HEIGHT + GAP + GAP + model + GAP + HEIGHT + GAP + HEIGHT;
    assert_eq!(one_row(wanted(190.0), &items, Some(SHORTER)).form, Form::Whole);
    assert_eq!(one_row(wanted(190.0) - 1.0, &items, Some(SHORTER)).form, Form::Level);
    assert_eq!(one_row(wanted(70.0), &items, Some(SHORTER)).form, Form::Level);
    assert_eq!(one_row(wanted(70.0) - 1.0, &items, Some(SHORTER)).form, Form::Mark);
    // A chip that has no shorter forms (the row is asked with none) says what it says and the row is a row where the words keep the floor.
    assert!(one_row(bar_in(300.0), &items, None).text < field::TEXT_FLOOR && !one_row(bar_in(300.0), &items, None).fits, "no mark to give: the whole chip leaves the words {}", one_row(bar_in(300.0), &items, None).text);
}

#[test]
fn a_model_that_has_no_level_goes_from_its_whole_chip_to_its_mark() {
    let items = long_name();
    let none = Short { level: None, mark: HEIGHT };
    let (wide, narrow) = (one_row(bar_in(700.0), &items, Some(none)), one_row(bar_in(380.0), &items, Some(none)));
    assert_eq!((wide.form, narrow.form), (Form::Whole, Form::Mark), "{wide:?} {narrow:?}");
    // A level that is not shorter than the chip is no form of it.
    let same = Short { level: Some(190.0), mark: HEIGHT };
    assert_eq!(one_row(bar_in(380.0), &items, Some(same)).form, Form::Mark);
}

#[test]
fn a_thread_that_cannot_attach_has_no_plus_and_the_words_begin_at_the_edge() {
    let no_plus: Vec<Item> = at_rest().into_iter().filter(|item| item.slot != Slot::Attach).collect();
    let (with, without) = (one_row(bar_in(700.0), &at_rest(), None), one_row(bar_in(700.0), &no_plus, None));
    assert_eq!(without.plan.rows, vec![vec![Slot::Model, Slot::Voice, Slot::Send]], "no `+` among the controls");
    assert_eq!(without.text - with.text, field::PLUS_INSET + HEIGHT + GAP, "the room that the `+` had, with the 4 that it stands in and the gap after it, is the words'");
}

#[test]
fn a_bar_with_no_model_is_the_old_row_and_the_controls_that_are_not_the_cards_are_not_in_it() {
    // An agent that says nothing of its models has no chip of it: the row is the `+`, the words, the mic and the send. The mode, the other settings, the ring and the rest are the
    // foot line's and never stand in the row, whatever the bar was handed.
    let items: Vec<Item> = [(Slot::Attach, HEIGHT), (Slot::Mode, 100.0), (Slot::Ring, HEIGHT), (Slot::More, MORE), (Slot::Voice, HEIGHT), (Slot::Send, HEIGHT)]
        .into_iter()
        .map(|(slot, width)| Item { slot, width })
        .collect();
    let row = one_row(bar_in(700.0), &items, None);
    assert_eq!(row.plan.rows, vec![vec![Slot::Attach, Slot::Voice, Slot::Send]]);
    assert_eq!(row.text, bar_in(700.0) - (field::PLUS_INSET + HEIGHT + GAP) - 2.0 * (GAP + HEIGHT));
}

#[test]
fn a_bar_with_no_width_and_no_controls_is_no_row_and_makes_no_number_that_is_not_one() {
    for width in [0.0f32, 1.0, f32::MIN_POSITIVE, 5.0] {
        let row = one_row(width, &[], None);
        assert!(!row.fits && row.text.is_finite(), "{width}: {row:?}");
        let alone = one_row(width, &at_rest(), Some(SHORTER));
        assert!(!alone.fits && alone.text.is_finite(), "{width}: {alone:?}");
    }
}

#[test]
fn the_stacked_cards_bar_keeps_its_four_controls_in_one_row_with_the_chip_as_whole_as_the_room_lets_it_be() {
    let items = long_name();
    // Held: the `+`, the voice and the send are 28 each and the chip is 190, 70 or 28, with 4 between the four: 286, 166 or 124 (`STACK_LEAST`).
    for (width, form) in [(400.0, Form::Whole), (286.0, Form::Whole), (285.9, Form::Level), (166.0, Form::Level), (165.9, Form::Mark), (STACK_LEAST, Form::Mark)] {
        let (plan, said) = stacked_forms(width, &items, Some(SHORTER)).unwrap_or_else(|| panic!("{width} has room for the four with the mark alone"));
        assert_eq!(said, form, "{width}");
        assert_eq!(plan.rows, vec![vec![Slot::Attach, Slot::Model, Slot::Voice, Slot::Send]], "{width}: one row, the `+` at the left and the model, the mic and the send at the right");
        assert!(plan.behind.is_empty());
    }
    assert!(stacked_forms(STACK_LEAST - 1.0, &items, Some(SHORTER)).is_none(), "a bar that cannot hold the four with the mark alone gives up");
    assert!(stacked_forms(400.0, &items, None).is_some_and(|(_, form)| form == Form::Whole));
    let with_mode: Vec<Item> = items.iter().copied().chain([Item { slot: Slot::Mode, width: 100.0 }]).collect();
    assert!(stacked_forms(400.0, &with_mode, Some(SHORTER)).is_none(), "a control that is not one of the four is the generic planner's");
    assert_eq!(card_rows(STACK_LEAST, true), 1);
    assert_eq!(card_rows(STACK_LEAST - 1.0, true), rows(STACK_LEAST - 1.0, true));
}
