//! Where the zones, the stops and the handle of the card stand: the numbers that the kit's slider maps a press by and the canvas draws by must
//! be the same ones, or a press lands on a stop that the picture does not show.

use crate::chat_ui::effort_card::card::cuts;
use crate::chat_ui::effort_card::engine::ROWS;
use crate::chat_ui::effort_card::paint::{CARD_PAD, CARD_W, CELL, GAP, HANDLE, PAD, PITCH, TRACK_H, x_of};
use crate::controls;

/// How wide the track is, which is the card less its room at both sides and the line round it.
const TRACK: f32 = CARD_W - 2.0 * CARD_PAD - 2.0;

#[test]
fn the_cuts_are_halfway_between_stops() {
    assert_eq!(cuts(3), vec![0.25, 0.75]);
    assert_eq!(cuts(2), vec![0.5]);
    assert_eq!(cuts(6).len(), 5);
    assert!(cuts(6).windows(2).all(|pair| pair[1] > pair[0]));
    assert!(cuts(1).is_empty() && cuts(0).is_empty());
}

#[test]
fn the_zones_of_three_to_eight_stops_fill_the_track_with_no_gap_and_each_is_a_finger_wide() {
    // EXTENDED for build86 (e2): the most is eight stops and no longer six; the test says it for 7 and 8 as it said it for the rest, and the way between two stops
    // keeps the 28 points that the brief set for eight (it is 34.0 for eight stops and 39.7 for seven, `tests/stops.rs`).
    // The stops stand between the two handle radii (and the air) of the track, which is as wide as the card less its room at both sides.
    let way = TRACK - 2.0 * PAD;
    for stops in 3..=8_usize {
        let cuts = cuts(stops);
        let mut end = 0.0;
        for ix in 0..stops {
            let left = if ix == 0 { 0.0 } else { PAD + cuts[ix - 1] * way };
            let right = if ix == stops - 1 { TRACK } else { PAD + cuts[ix] * way };
            assert!((left - end).abs() < 1e-3, "{stops} stops: zone {ix} begins where the one before ends");
            assert!(right - left >= controls::HIT, "{stops} stops: zone {ix} is {} points wide, a finger needs {}", right - left, controls::HIT);
            end = right;
        }
        assert!((end - TRACK).abs() < 1e-3, "{stops} stops: the last zone ends with the track");
        assert!(way / (stops - 1) as f32 >= 28.0, "{stops} stops: the way between two stops is {} points", way / (stops - 1) as f32);
    }
}

#[test]
fn the_handle_at_an_end_is_as_far_from_the_end_as_from_the_top_of_the_track() {
    assert_eq!(PAD - HANDLE / 2.0, GAP, "the air at the end is the gap");
    assert_eq!((TRACK_H - HANDLE) / 2.0, GAP, "and so is the air above and below");
    assert_eq!(x_of(0.0, TRACK), PAD);
    assert_eq!(x_of(1.0, TRACK), TRACK - PAD);
}

#[test]
fn a_place_is_a_point_along_the_way_between_the_first_stop_and_the_last_on_any_width() {
    for width in [200.0_f32, 262.0, 300.0, 600.0] {
        let mut before = x_of(0.0, width);
        for step in 1..=20 {
            let at = x_of(step as f32 / 20.0, width);
            assert!(at > before, "{width}: the handle moves along as the place does");
            before = at;
        }
        assert_eq!(x_of(-3.0, width), x_of(0.0, width), "{width}: a place before the first stop is the first");
        assert_eq!(x_of(3.0, width), x_of(1.0, width), "{width}: and one after the last is the last");
        assert!((x_of(0.5, width) - width / 2.0).abs() < 1e-3, "{width}: the middle of the way is the middle of the track");
    }
}

#[test]
fn a_cell_is_smaller_than_the_room_it_has_and_the_rows_of_them_fit_the_track() {
    const { assert!(CELL < PITCH) };
    let rows_h = ROWS as f32 * PITCH;
    assert!(rows_h <= TRACK_H - 2.0 * GAP + (PITCH - CELL), "the rows of cells stand inside the track with air above and below: {rows_h}");
}
