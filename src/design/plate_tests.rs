//! What a plate (`Surface::plate`: the capsule that holds round buttons or the chips of a strip) holds and how what it holds sits in it. These are the rules of the table in `rhythm`, not
//! its sizes: a disc fits every plate and is as far from its end as from its top, a plate's width follows from its discs and its thickness, and no plate is thicker than the capsules of its row.

use super::rhythm::{PLATE, PLATE_DISC, RIM, plate_width, room_in};
use super::*;

/// Every thickness a plate has: the plain one, and the capsules and the chips of each row of tabs in each look (a floating strip's capsule of tabs is as thick as its chips).
fn thicknesses() -> [(&'static str, f32); 9] {
    [
        ("plain", PLATE),
        ("strip capsules, comfortable", TOP_ROW_COMFORTABLE.strip.capsule),
        ("strip capsules, compact", TOP_ROW_COMPACT.strip.capsule),
        ("strip chips, comfortable", TOP_ROW_COMFORTABLE.strip.chip),
        ("strip chips, compact", TOP_ROW_COMPACT.strip.chip),
        ("foot capsules, comfortable", TOP_ROW_COMFORTABLE.foot.capsule),
        ("foot capsules, compact", TOP_ROW_COMPACT.foot.capsule),
        ("foot chips, comfortable", TOP_ROW_COMFORTABLE.foot.chip),
        ("foot chips, compact", TOP_ROW_COMPACT.foot.chip),
    ]
}

#[test]
fn a_disc_fits_every_plate_with_the_same_room_at_its_end_as_above_and_below_it() {
    for (place, thick) in thicknesses() {
        assert!(thick >= PLATE_DISC + 2.0 * RIM, "{place}: a plate of {thick} holds a disc of {PLATE_DISC} and its own hairline");
        let room = room_in(thick, PLATE_DISC);
        // Inside the hairline the disc has `room` above it and below it and, at the end of the plate, the same: so the disc is concentric with the end, a half circle.
        assert_eq!(2.0 * (room + RIM) + PLATE_DISC, thick, "{place}: the room at the end is the room above and below the disc");
    }
    assert_eq!(room_in(PLATE_DISC + 2.0 * RIM, PLATE_DISC), 0.0, "a plate that is exactly a disc and its hairline holds it flush");
    assert_eq!(room_in(0.0, PLATE_DISC), 0.0, "a plate too thin for the disc has no negative room");
}

#[test]
fn a_plate_is_as_wide_as_its_discs_side_by_side_and_what_its_thickness_has_over_one_disc() {
    for (place, thick) in thicknesses() {
        for discs in 1..=4 {
            // The discs stand at a pitch of their own width; the plate has over them its thickness less one disc: the two half circles of its ends, whatever the room of the ends is.
            assert_eq!(plate_width(discs, thick), discs as f32 * PLATE_DISC + (thick - PLATE_DISC), "{place}: {discs} discs");
            assert!(plate_width(discs, thick) >= thick, "{place}: {discs} discs: a plate is not narrower than it is thick");
        }
    }
    assert_eq!(plate_width(1, PLATE), PLATE, "a plate that holds one disc and is as thick as it is is a circle");
}

#[test]
fn no_plate_is_thicker_than_the_capsules_of_its_row_and_the_plain_one_is_the_least_of_them() {
    for (place, thick) in thicknesses() {
        assert!(thick >= PLATE, "{place}: {thick} is under the plain plate");
    }
    for (place, row) in [
        ("strip, comfortable", TOP_ROW_COMFORTABLE.strip),
        ("strip, compact", TOP_ROW_COMPACT.strip),
        ("foot, comfortable", TOP_ROW_COMFORTABLE.foot),
        ("foot, compact", TOP_ROW_COMPACT.foot),
    ] {
        assert!(PLATE <= row.chip, "{place}: a chip of {} is under the plain plate of {PLATE}, which would stand taller than the chips of its row", row.chip);
        assert!(row.chip <= row.capsule, "{place}: a chip of {} is thicker than the capsules of its row, {}", row.chip, row.capsule);
        assert!(row.capsule < row.row, "{place}: a capsule of {} fills a row of {}", row.capsule, row.row);
    }
}

#[test]
fn a_disc_of_a_plate_is_not_smaller_than_what_a_pointer_is_given_and_not_larger_than_a_control() {
    // The disc is the whole of the box that is hit (`controls::HIT`, the box of an icon button) and has a name of its own, smaller than the control that stands bare on the bar, in a
    // field or as a chip: the control is not changed by it.
    const { assert!(PLATE_DISC >= crate::controls::HIT, "a button in a plate is hit in all of its disc and the disc is not under the least that is hit") };
    const { assert!(PLATE_DISC <= rhythm::CONTROL, "a disc of a plate is not larger than a control") };
}
