//! The chip of the model where its name does not fit whole and the words keep their least (`one_row`): the name is cut by the room that is left, down to `MODEL_LEAST`, and only under that is the
//! chip its mark alone. A model that says a level has its mark and its name for the cut chip, a model that says none has its whole chip.

use super::super::field;
use super::*;

/// The controls of the card at rest, the chip being as wide as the name of an agent's gateway makes it: 190 points.
fn items() -> Vec<Item> {
    [(Slot::Attach, HEIGHT), (Slot::Model, 190.0), (Slot::Voice, HEIGHT), (Slot::Send, HEIGHT)].into_iter().map(|(slot, width)| Item { slot, width }).collect()
}

/// A model that says how much it thinks: its mark and its name only are 130 points, and its mark alone `HEIGHT`.
const SAYS_A_LEVEL: Short = Short { name: Some(130.0), mark: HEIGHT, full: None };

/// A model that says none: its whole chip is its mark and its name.
const SAYS_NONE: Short = Short { name: None, mark: HEIGHT, full: None };

/// The bar that leaves the chip of `model` points the words' least and no more (the sum is the one of `row_tests`).
fn wanted(model: f32) -> f32 {
    field::TEXT_LEAST + field::PLUS_INSET + HEIGHT + GAP + GAP + model + GAP + HEIGHT + GAP + HEIGHT + field::SEND_INSET
}

#[test]
fn a_name_that_does_not_fit_is_cut_by_the_room_down_to_its_least_and_only_then_it_is_its_mark_alone() {
    let at = |model: f32, short: Short| one_row(wanted(model), &items(), Some(short), None);
    for (short, form) in [(SAYS_A_LEVEL, Form::Name), (SAYS_NONE, Form::Whole)] {
        let wide = if short.name.is_some() { 130.0 } else { 190.0 };
        // The chip as it stands fits: nothing is cut.
        let whole = at(wide, short);
        assert_eq!((whole.form, whole.plan.model), (form, None), "{short:?}: {whole:?}");
        // A point less and the name is cut to the room that is left, which the words have not given up: they keep their least.
        for model in [wide - 1.0, 120.0, MODEL_LEAST + 10.0, MODEL_LEAST] {
            let row = at(model, short);
            assert_eq!(row.form, form, "{short:?} in {model}: {row:?}");
            assert!(row.plan.model.is_some_and(|room| (room - model).abs() < 0.01), "the chip is made as wide as the room that is left: {short:?} in {model}: {row:?}");
            assert!((row.text - field::TEXT_LEAST).abs() < 0.01 && row.fits, "{short:?} in {model}: {row:?}");
        }
        // Under what a name is known by, the mark is all that is said.
        let mark = at(MODEL_LEAST - 1.0, short);
        assert_eq!((mark.form, mark.plan.model), (Form::Mark, None), "{short:?}: {mark:?}");
    }
}

#[test]
fn a_chip_that_has_no_shorter_forms_is_never_cut_by_the_row() {
    let row = one_row(wanted(150.0), &items(), None, None);
    assert_eq!((row.form, row.plan.model), (Form::Whole, None), "{row:?}");
    assert!(row.text < field::TEXT_LEAST, "the words have less than their least and the row says so: {row:?}");
}

#[test]
fn the_stacked_card_cuts_a_name_by_the_room_beside_its_controls_before_it_says_the_mark_alone() {
    // The row holds the `+`, the voice and the send, and the chip with a gap before each: what is beside them is the room of the chip.
    let at = |room: f32, short: Short| stacked_forms(room + 3.0 * HEIGHT + 3.0 * GAP, &items(), Some(short), None).expect("the four stand in the row");
    for (short, form) in [(SAYS_A_LEVEL, Form::Name), (SAYS_NONE, Form::Whole)] {
        let wide = if short.name.is_some() { 130.0 } else { 190.0 };
        let (plan, said, _) = at(wide, short);
        assert_eq!((said, plan.model), (form, None), "the chip as it stands fits: nothing is cut: {short:?}");
        for room in [wide - 1.0, 120.0, MODEL_LEAST + 10.0, MODEL_LEAST] {
            let (plan, said, _) = at(room, short);
            assert_eq!(said, form, "{short:?} in {room}");
            assert!(plan.model.is_some_and(|cut| (cut - room).abs() < 0.01), "the chip is made as wide as the room: {short:?} in {room}: {plan:?}");
        }
        let (plan, said, _) = at(MODEL_LEAST - 1.0, short);
        assert_eq!((said, plan.model), (Form::Mark, None), "under what a name is known by, the mark is all that is said: {short:?}");
    }
}
