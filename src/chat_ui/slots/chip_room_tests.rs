//! The chip of a model whose name is longer than the short chip says it (`Form::Full`): where the short chip fits, the chip takes what the words can spare (they keep
//! `field::TEXT_LEAST`), up to the name whole, and the layout cuts what is beyond the room (`Plan::model`); where the short chip does not fit, the ladder is what it was. The pane's
//! own numbers are the bar's, as `row_tests` has them.

use super::super::{COLUMN, S4, field};
use super::*;

/// The bar's width in a pane that is `pane` wide: the margin of the column on both sides, at most the column, and what the card keeps at each side of its controls.
fn bar_in(pane: f32) -> f32 {
    (pane - 2.0 * S4).min(COLUMN) - 2.0 * field::SIDE_CONTROLS
}

/// The controls of the card at rest, the chip being the short one that a name of 22 letters makes: 190 points.
fn items() -> Vec<Item> {
    [(Slot::Attach, HEIGHT), (Slot::Model, 190.0), (Slot::Voice, HEIGHT), (Slot::Send, HEIGHT)].into_iter().map(|(slot, width)| Item { slot, width }).collect()
}

/// The chip with its name whole is 300 points; with its mark and its level it is 70, and with its mark alone `HEIGHT`.
const WITH_ROOM: Short = Short { level: Some(70.0), mark: HEIGHT, full: Some(300.0) };

/// The bar that leaves the chip of `model` points the words' least and no more: the `+` with its inset and gap, and the model, the voice and the send with a gap before each, and the
/// inset that the last control stands in from the bar's end (`field::SEND_INSET`). Mended to the facts of today's main (2026-11-22, the squash of `pack_small_mends_mac_1120`): this
/// pack was written before main gave the end of the row that inset (his A1037g) and before the bar's controls were 24 points high, so it had neither the term nor the controls' size
/// by name; the test said 28 and 286 in numbers, and the sums below take them from `HEIGHT` and `GAP`.
fn wanted(model: f32) -> f32 {
    field::TEXT_LEAST + field::PLUS_INSET + HEIGHT + GAP + GAP + model + GAP + HEIGHT + GAP + HEIGHT + field::SEND_INSET
}

#[test]
fn a_chip_with_a_longer_name_takes_what_the_words_can_spare_and_the_name_is_cut_only_at_that_room() {
    // A bar that has 300 for the chip and the words' least: the name is whole and nothing is cut.
    let whole = one_row(wanted(300.0), &items(), Some(WITH_ROOM), None);
    assert_eq!((whole.form, whole.plan.model), (Form::Full, None), "{whole:?}");
    assert!((whole.text - field::TEXT_LEAST).abs() < 0.01, "the words keep exactly their least when the chip has all it wants of the room: {}", whole.text);
    // A wider bar has the words more, and the chip no more than its name.
    let wider = one_row(wanted(300.0) + 100.0, &items(), Some(WITH_ROOM), None);
    assert_eq!((wider.form, wider.plan.model), (Form::Full, None), "{wider:?}");
    assert!((wider.text - (field::TEXT_LEAST + 100.0)).abs() < 0.01, "{}", wider.text);
    // A bar that has 250 for it: the chip is made as wide as that and the layout cuts the name; the words keep their least.
    let cut = one_row(wanted(250.0), &items(), Some(WITH_ROOM), None);
    assert_eq!(cut.form, Form::Full, "{cut:?}");
    assert!(cut.plan.model.is_some_and(|room| (room - 250.0).abs() < 0.01), "the name is cut at the room that the row has: {cut:?}");
    assert!((cut.text - field::TEXT_LEAST).abs() < 0.01, "{}", cut.text);
    assert_eq!(cut.plan.rows, vec![vec![Slot::Attach, Slot::Model, Slot::Voice, Slot::Send]]);
}

#[test]
fn a_row_that_has_no_more_than_the_short_chip_is_as_it_was() {
    // From the room that the short chip needs (190) down: no spare room, so no longer name, and then the ladder of the short forms as before.
    for (model, form) in [(190.0, Form::Whole), (189.0, Form::Level), (70.0, Form::Level), (69.0, Form::Mark)] {
        let row = one_row(wanted(model), &items(), Some(WITH_ROOM), None);
        assert_eq!((row.form, row.plan.model), (form, None), "a bar with {model} for the chip: {row:?}");
        assert_eq!(row, one_row(wanted(model), &items(), Some(Short { full: None, ..WITH_ROOM }), None), "a name that the short chip says whole changes nothing");
    }
    // A name that the short chip says whole has no chip of its own for room, and one that is no wider than the short chip is none either.
    for full in [None, Some(190.0), Some(150.0)] {
        let row = one_row(bar_in(900.0), &items(), Some(Short { full, ..WITH_ROOM }), None);
        assert_eq!((row.form, row.plan.model), (Form::Whole, None), "{full:?}: {row:?}");
    }
}

#[test]
fn the_stacked_cards_bar_says_the_name_by_the_room_that_is_left() {
    // The `+`, the voice and the send are `HEIGHT` each and a gap stands between the four (`beside`: what the three controls and the three gaps hold), the chip is 190 with the short name:
    // that is held at `beside` + 190. The chip with its name whole is 300, so it is held at `beside` + 300. (Mended to the new fact: the numbers were 28 each, 286 and 396, and the bar's
    // controls are 24 now.)
    let beside = 3.0 * HEIGHT + 3.0 * GAP;
    let at = |width: f32| stacked_forms(width, &items(), Some(WITH_ROOM), None).unwrap_or_else(|| panic!("{width} has room for the four"));
    let (plan, form, _) = at(beside + 300.0 + 4.0);
    assert_eq!((form, plan.model), (Form::Full, None), "a bar that holds the four with the name whole says it whole");
    let (plan, form, _) = at(350.0);
    assert_eq!(form, Form::Full);
    assert!(plan.model.is_some_and(|room| (room - (350.0 - beside)).abs() < 0.01), "the name is cut at the room that is left: {plan:?}");
    let (plan, form, _) = at(beside + 190.0);
    assert_eq!((form, plan.model), (Form::Whole, None), "a bar that holds the short chip and no more is as it was");
    assert_eq!(at(beside + 190.0 - 0.1).1, Form::Level);
}
