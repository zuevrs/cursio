//! What the one row is given of a bar (`one_row`) and what the stacked card's bar is (`stacked_forms`): the room the words have between the `+` at their left and the model's chip, the mic
//! and the send at their right, how much of the chip is said for that room, and where the card is not a row at all. The pane's own numbers (the column's margin, what the card keeps at
//! each side of its controls) are the bar's, as `slots::tests` has them. Rewritten for build305 (the owner's A910, way C: the model's chip is in the card's row): the row had the `+`,
//! the words, the mic and the send, and the model's chip was in the foot line under the card. Mended for the owner's A1395: the foot line is gone, and the chip of the mode and the ring
//! of the context are in the card's row too.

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

/// The same with a model whose name is as long as a gateway's (`deepseek-official Max`): a chip of 190 whole, 70 with its mark and its name only, and 28 with its mark alone.
fn long_name() -> Vec<Item> {
    at_rest().into_iter().map(|item| if item.slot == Slot::Model { Item { slot: Slot::Model, width: 190.0 } } else { item }).collect()
}

const SHORTER: Short = Short { name: Some(70.0), mark: HEIGHT, full: None };

#[test]
fn a_thread_at_rest_is_a_row_in_a_pane_of_700_and_the_words_have_all_that_the_controls_leave() {
    let row = one_row(bar_in(700.0), &at_rest(), None, None);
    assert!(row.fits, "{row:?}");
    // The bar is 652 wide: the `+`, the 4 that it stands in from the bar's room (so that it is 12 in from the card's edge) and its gap are 36, and at the right the model, the voice and
    // the send take their widths with 4 before each, and the send ends 4 in from the bar's room as the `+` begins (his A1037g: so that it is 12 in from the card's edge too; the words and
    // the model's chip gave those 4).
    assert_eq!(row.text, bar_in(700.0) - (field::PLUS_INSET + HEIGHT + GAP) - field::SEND_INSET - (GAP + 130.0 + GAP + HEIGHT + GAP + HEIGHT));
    assert!(row.text > 400.0, "the words have most of the row: {}", row.text);
    assert_eq!(row.form, Form::Whole);
    assert_eq!(row.plan.rows, vec![vec![Slot::Attach, Slot::Model, Slot::Voice, Slot::Send]], "the `+` first, at the left of the words, and the model, the mic and the send at their right");
}

#[test]
fn the_chip_says_less_before_the_words_have_less_than_their_least_and_the_row_is_a_row_down_to_the_floor() {
    let items = long_name();
    let at = |pane: f32| one_row(bar_in(pane), &items, Some(SHORTER), None);
    // The whole chip (190) leaves the words their least (120) from a bar of 406 (a pane of 454); the chip with its mark and its name (70) from a bar of 286 (a pane of 334); under that it is
    // its mark alone (24), and the words have their floor of 88 from a bar of 208 (a pane of 256). Mended to the new fact (the words keep 120 where they kept 160, so the two edges are 40
    // points of pane nearer): they were 494 and 374. (Before that: the controls are 24 and were 28, so each edge is 12 points of pane nearer, and the floor 16: three controls stand in the
    // row beside the words and four beside the mark alone.) The last control ends 4 in from the bar's room (`field::SEND_INSET`, his A1037g), and the words and the chip give those 4.
    for (pane, form) in [(900.0, Form::Whole), (520.0, Form::Whole), (454.0, Form::Whole), (453.0, Form::Name), (400.0, Form::Name), (334.0, Form::Name), (333.0, Form::Mark), (300.0, Form::Mark), (290.0, Form::Mark)] {
        let row = at(pane);
        assert!(row.fits, "a pane of {pane} is a row: {row:?}");
        assert_eq!(row.form, form, "a pane of {pane}: {row:?}");
        assert_eq!(row.plan.rows, vec![vec![Slot::Attach, Slot::Model, Slot::Voice, Slot::Send]], "the controls of the row are the same whatever the chip says: a pane of {pane}");
        if form != Form::Mark {
            assert!(row.text >= field::TEXT_LEAST - EPS, "the words keep their least with the chip as it is: a pane of {pane}: {}", row.text);
        }
    }
    assert!(!at(255.0).fits && at(256.0).fits, "the floor of the words ({}) is the edge: {} at 255 and {} at 256", field::TEXT_FLOOR, at(255.0).text, at(256.0).text);
    // The edge of each form is whole: the room that a form needs gives it, a point less gives the next.
    let wanted = |model: f32| field::TEXT_LEAST + field::PLUS_INSET + HEIGHT + GAP + GAP + model + GAP + HEIGHT + GAP + HEIGHT + field::SEND_INSET;
    assert_eq!(one_row(wanted(190.0), &items, Some(SHORTER), None).form, Form::Whole);
    assert_eq!(one_row(wanted(190.0) - 1.0, &items, Some(SHORTER), None).form, Form::Name);
    assert_eq!(one_row(wanted(70.0), &items, Some(SHORTER), None).form, Form::Name);
    assert_eq!(one_row(wanted(70.0) - 1.0, &items, Some(SHORTER), None).form, Form::Mark);
    // A chip that has no shorter forms (the row is asked with none) says what it says and the row is a row where the words keep the floor.
    assert!(one_row(bar_in(300.0), &items, None, None).text < field::TEXT_FLOOR && !one_row(bar_in(300.0), &items, None, None).fits, "no mark to give: the whole chip leaves the words {}", one_row(bar_in(300.0), &items, None, None).text);
}

#[test]
fn a_model_that_has_no_level_goes_from_its_whole_chip_to_its_mark() {
    let items = long_name();
    let none = Short { name: None, mark: HEIGHT, full: None };
    // Mended to the new fact: the words keep 120 where they kept 160, so a pane of 380 leaves the chip the room to be cut at (116, over its least of 96) and the pane that is only
    // for its mark is 340 (76 of room).
    let (wide, narrow) = (one_row(bar_in(700.0), &items, Some(none), None), one_row(bar_in(340.0), &items, Some(none), None));
    assert_eq!((wide.form, narrow.form), (Form::Whole, Form::Mark), "{wide:?} {narrow:?}");
    // A name chip that is not shorter than the whole chip is no form of it.
    let same = Short { name: Some(190.0), mark: HEIGHT, full: None };
    assert_eq!(one_row(bar_in(340.0), &items, Some(same), None).form, Form::Mark);
}

#[test]
fn a_thread_that_cannot_attach_has_no_plus_and_the_words_begin_at_the_edge() {
    let no_plus: Vec<Item> = at_rest().into_iter().filter(|item| item.slot != Slot::Attach).collect();
    let (with, without) = (one_row(bar_in(700.0), &at_rest(), None, None), one_row(bar_in(700.0), &no_plus, None, None));
    assert_eq!(without.plan.rows, vec![vec![Slot::Model, Slot::Voice, Slot::Send]], "no `+` among the controls");
    assert_eq!(without.text - with.text, field::PLUS_INSET + HEIGHT + GAP, "the room that the `+` had, with the 4 that it stands in and the gap after it, is the words'");
}

#[test]
fn the_last_control_ends_as_far_in_as_the_plus_begins_and_a_row_with_nothing_at_its_right_has_no_such_end() {
    // His A1037g: the round button that ends the row stands where the `+` stands at the other edge, so the room of the words is `SEND_INSET` less with any control at the right of them.
    let (with, without) = (one_row(bar_in(700.0), &at_rest(), None, None), one_row(bar_in(700.0), &[Item { slot: Slot::Attach, width: HEIGHT }], None, None));
    assert_eq!(field::SEND_INSET, field::PLUS_INSET, "the end of the row is the mirror of its beginning");
    assert_eq!(without.text, bar_in(700.0) - (field::PLUS_INSET + HEIGHT + GAP), "nothing at the right: the words go to the bar's edge");
    assert_eq!(with.text, bar_in(700.0) - (field::PLUS_INSET + HEIGHT + GAP) - field::SEND_INSET - (GAP + 130.0 + GAP + HEIGHT + GAP + HEIGHT));
}

#[test]
fn a_bar_with_no_model_has_the_mode_and_the_ring_in_its_row_and_a_control_that_is_not_the_rows_is_not_a_row() {
    // An agent that says nothing of its models has no chip of it: the row is the `+`, the words, the mode, the ring, the mic and the send. (Mended to the new fact: the mode and the ring were
    // the foot line's and never stood in the row.) A control that has no place in the row, a setting that is not the usual, makes the card the stacked card, whatever the width.
    let items: Vec<Item> = [(Slot::Attach, HEIGHT), (Slot::Mode, 100.0), (Slot::Ring, HEIGHT), (Slot::More, MORE), (Slot::Voice, HEIGHT), (Slot::Send, HEIGHT)]
        .into_iter()
        .map(|(slot, width)| Item { slot, width })
        .collect();
    let row = one_row(bar_in(700.0), &items, None, None);
    assert_eq!(row.plan.rows, vec![vec![Slot::Attach, Slot::Mode, Slot::Ring, Slot::Voice, Slot::Send]]);
    assert_eq!(row.text, bar_in(700.0) - (field::PLUS_INSET + HEIGHT + GAP) - field::SEND_INSET - (GAP + 100.0) - 3.0 * (GAP + HEIGHT));
    assert!(row.fits, "{row:?}");
    let with_setting: Vec<Item> = items.iter().copied().chain([Item { slot: Slot::Other(0), width: 120.0 }]).collect();
    assert!(!one_row(bar_in(700.0), &with_setting, None, None).fits, "a setting that is not the usual has no place in the row");
}

#[test]
fn the_mode_says_its_picture_alone_before_the_model_says_less_and_the_ring_stands_after_the_model() {
    // The chip of the mode gives up its words first (28 wide with its picture alone), and only then the model's chip says its mark and its name, and then its mark alone.
    let mut items = at_rest();
    items.push(Item { slot: Slot::Mode, width: 96.0 });
    items.push(Item { slot: Slot::Ring, width: HEIGHT });
    let wanted = |mode: f32, model: f32| {
        field::TEXT_LEAST + field::PLUS_INSET + HEIGHT + GAP + (GAP + mode) + (GAP + model) + 3.0 * (GAP + HEIGHT) + field::SEND_INSET
    };
    let at = |width: f32| one_row(width, &items, Some(SHORTER), Some(28.0));
    let whole = at(wanted(96.0, 130.0));
    assert_eq!((whole.form, whole.narrow, whole.fits), (Form::Whole, false, true), "{whole:?}");
    assert_eq!(whole.plan.rows, vec![vec![Slot::Attach, Slot::Mode, Slot::Model, Slot::Ring, Slot::Voice, Slot::Send]], "the mode before the model, the ring after it");
    let picture = at(wanted(96.0, 130.0) - 1.0);
    assert_eq!((picture.form, picture.narrow), (Form::Whole, true), "the mode gives up its words and the model keeps its own: {picture:?}");
    let named = at(wanted(28.0, 130.0) - 1.0);
    assert_eq!((named.form, named.narrow), (Form::Name, true), "{named:?}");
    let mark = at(wanted(28.0, 70.0) - 1.0);
    assert_eq!((mark.form, mark.narrow), (Form::Mark, true), "{mark:?}");
}

#[test]
fn words_that_need_more_room_than_the_least_have_the_chips_say_less_for_them_before_the_card_is_stacked() {
    // The words that are written are one line where the row gives them what they need (`field::room_for_line`): the chips say less for that, in the order of the ladder, and the words of an
    // empty field keep their least whatever is asked. What even the shortest chips cannot give is a line that does not fit, and the card is the stacked one for it (`field::fits_one_line`).
    let mut items = at_rest();
    items.push(Item { slot: Slot::Mode, width: 96.0 });
    items.push(Item { slot: Slot::Ring, width: HEIGHT });
    let width = field::TEXT_LEAST + field::PLUS_INSET + HEIGHT + GAP + (GAP + 96.0) + (GAP + 130.0) + 3.0 * (GAP + HEIGHT) + field::SEND_INSET;
    let at = |wanted: f32| one_row_for(width, &items, Some(SHORTER), Some(28.0), wanted);
    assert_eq!(at(0.0), one_row(width, &items, Some(SHORTER), Some(28.0)), "nothing written asks for nothing");
    assert_eq!(at(field::TEXT_LEAST - 20.0), at(0.0), "words that need less than the least have the least, as the words of an empty field do");
    let whole = at(field::TEXT_LEAST);
    assert_eq!((whole.form, whole.narrow), (Form::Whole, false), "{whole:?}");
    let picture = at(field::TEXT_LEAST + 40.0);
    assert_eq!((picture.form, picture.narrow, picture.fits), (Form::Whole, true, true), "the mode gives its words up first: {picture:?}");
    assert!(picture.text >= field::TEXT_LEAST + 40.0 - EPS, "and the words have what they need: {}", picture.text);
    let named = at(picture.text + 1.0);
    assert_eq!((named.form, named.narrow), (Form::Name, true), "then the model its name: {named:?}");
    let mark = at(named.text + 1.0);
    assert_eq!((mark.form, mark.narrow), (Form::Mark, true), "then its mark alone: {mark:?}");
    let beyond = at(mark.text + 1.0);
    assert_eq!((beyond.form, beyond.narrow, beyond.fits), (Form::Mark, true, true), "a line that needs more than the shortest chips leave is the row that they make: {beyond:?}");
    assert!(beyond.text < mark.text + 1.0, "and the line does not fit it: {} of {}", beyond.text, mark.text + 1.0);
}

#[test]
fn a_bar_with_no_width_and_no_controls_is_no_row_and_makes_no_number_that_is_not_one() {
    for width in [0.0f32, 1.0, f32::MIN_POSITIVE, 5.0] {
        let row = one_row(width, &[], None, None);
        assert!(!row.fits && row.text.is_finite(), "{width}: {row:?}");
        let alone = one_row(width, &at_rest(), Some(SHORTER), None);
        assert!(!alone.fits && alone.text.is_finite(), "{width}: {alone:?}");
    }
}

#[test]
fn the_stacked_cards_bar_keeps_its_four_controls_in_one_row_with_the_chip_as_whole_as_the_room_lets_it_be() {
    let items = long_name();
    // Held: the `+`, the voice and the send are 24 each and the chip is 190, 70 or 24, with 4 between the four: 274, 154 or 108 (`STACK_LEAST`). Mended to the new fact (the controls were 28:
    // 286, 166 and 124).
    for (width, form) in [(400.0, Form::Whole), (274.0, Form::Whole), (273.9, Form::Name), (154.0, Form::Name), (153.9, Form::Mark), (STACK_LEAST, Form::Mark)] {
        let (plan, said, _) = stacked_forms(width, &items, Some(SHORTER), None).unwrap_or_else(|| panic!("{width} has room for the four with the mark alone"));
        assert_eq!(said, form, "{width}");
        assert_eq!(plan.rows, vec![vec![Slot::Attach, Slot::Model, Slot::Voice, Slot::Send]], "{width}: one row, the `+` at the left and the model, the mic and the send at the right");
        assert!(plan.behind.is_empty());
    }
    assert!(stacked_forms(STACK_LEAST - 1.0, &items, Some(SHORTER), None).is_none(), "a bar that cannot hold the four with the mark alone gives up");
    assert!(stacked_forms(400.0, &items, None, None).is_some_and(|(_, form, _)| form == Form::Whole));
    let with_setting: Vec<Item> = items.iter().copied().chain([Item { slot: Slot::Other(0), width: 100.0 }]).collect();
    assert!(stacked_forms(400.0, &with_setting, Some(SHORTER), None).is_none(), "a control that is not one of the row's is the generic planner's");
    assert_eq!(card_rows(STACK_LEAST, true), 1);
    assert_eq!(card_rows(STACK_LEAST - 1.0, true), rows(STACK_LEAST - 1.0, true));
}
