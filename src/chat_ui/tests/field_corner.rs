//! The corner of the writing field, as numbers (his A964e: Cursor's input reads 0.30 of its height at the corner, the field read 0.17 to 0.22 with the panel's 14, and it was
//! the same in every state). The field has a corner of its own now, `design::R_FIELD`, and the panels that stand over it keep the 14 of a panel. How it is drawn, at the usual
//! width and at 300 points, is in `window_tests/field_corner_window.rs`.

use super::*;

#[test]
fn the_field_has_a_corner_of_its_own_that_is_nearly_a_capsule_at_its_one_row_and_never_more() {
    let share = design::R_FIELD / field::ONE_ROW;
    // The silhouette measure that gave the numbers (how far along its edge a shape leaves the straight) reads 0.19 of the height on a true 14 of 44 and 0.30 on a true 20 of 44,
    // and the true share of a corner that reads 0.30 is 0.45 or 0.46: so the field's corner is about that share of the one row, and a capsule (0.50) is the most there is.
    // The one row is 40 now (it was 44), and the pin is kept as it was, not widened: the corner is 18, which is the same 0.45 of the row (20 on 40 would have been the capsule's 0.50).
    assert!((0.42..=0.48).contains(&share), "the field's corner is {} of the one row of {}: {share:.3}", design::R_FIELD, field::ONE_ROW);
    const { assert!(design::R_FIELD > design::R_PANEL, "rounder than a panel's corner, which the field read at 0.19") };
    const { assert!(design::R_FIELD * 2.0 <= field::ONE_ROW, "no more than a capsule at the one row: the corner is half its height at the most") };
    const { assert!(design::R_PANEL < design::R_FULL && design::R_FIELD < design::R_FULL, "and a rung that is not a pill") };
}

#[test]
fn the_panels_keep_their_corner_and_the_look_rules_know_the_fields_number() {
    assert_eq!(design::R_PANEL, 14.0, "the corner of a panel is what it was");
    assert_eq!(crate::look_rules::FIELD_CORNER, design::R_FIELD, "the lint of the corners knows the same 20 that the design has");
}
