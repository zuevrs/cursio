//! The corner of the writing field, as a relation to its row (his A964e: Cursor's input reads 0.30 of its height at the corner, the field read 0.17 to 0.22 with the panel's
//! corner, and it was the same in every state). The field is the form `Composer`, and the cards that stand over it are `Card`, as every card of the Thread is. How it is drawn, at the usual width and at
//! 300 points, is in `window_tests/field_corner_window.rs`.

use super::*;
use crate::design::Form;

#[test]
fn the_field_has_a_corner_of_its_own_that_is_a_capsule_at_its_one_row_and_never_more() {
    const { assert!(Form::Composer.corner().points() * 2.0 <= field::ONE_ROW, "no more than a capsule at the one row: the corner is half its height at the most") };
    assert!(!Form::Composer.corner().is_capsule(), "a rung that is not a pill: the field grows taller than its one row and keeps its corner");
}
