//! The plate of the vertical list as numbers (`plate.rs`, `build289_vertical_list_glide`): where it is at a time after a pick, what a second pick does
//! to it, and that a change of layout is not a pick. There is no window and no clock of the process here: every time is a made-up `Instant` and the spring is read
//! at `at`, so none of it depends on `widgets::moves` or on how fast the machine is.

use super::plate::{Plate, Spot, within};
use crate::design::springs::{self, Glide};
use std::time::{Duration, Instant};

/// The moment `ms` after `start`.
fn after(start: Instant, ms: u64) -> Instant {
    start + Duration::from_millis(ms)
}

/// A row of the ordinary height at `top`.
fn row(top: f32) -> Spot {
    Spot::new(top, 32.0)
}

/// Where the rail's own square would be for one number: the plate rides the same spring.
fn rail(from: f32, to: f32, began: Instant, now: Instant) -> f32 {
    Glide::<1>::between(springs::SETTLE, [from], [to], began).at(now)[0]
}

/// A plate that has come to rest under the row of tab 1 at `top`.
fn resting(top: f32, now: Instant) -> Plate {
    Plate::follow(None, Some((1, row(top))), now).expect("a row in front has a plate")
}

#[test]
fn a_pick_glides_the_plate_from_the_top_it_had_to_the_top_of_the_new_row_on_the_rails_spring() {
    let start = Instant::now();
    let rest = resting(96.0, start);
    assert_eq!(rest.at(start), row(96.0));
    assert!(rest.settled(start), "a plate that was just put under its row has nowhere to go");

    let pick = after(start, 1000);
    let plate = Plate::follow(Some(rest), Some((2, row(160.0))), pick).expect("the row that is now in front has the plate");
    assert_eq!(plate.tab, 2);
    assert_eq!(plate.at(pick).top, 96.0, "it begins where it was: the frame of the pick shows no jump");
    assert!(!plate.settled(pick), "and it has a row to go to");
    for ms in [20, 40, 70, 100, 135, 200] {
        let top = plate.at(after(pick, ms)).top;
        assert_eq!(top, rail(96.0, 160.0, pick, after(pick, ms)), "{ms} ms after the pick the plate is where the rail's spring has it");
        assert!(top > 96.0 && top < 164.0, "{ms} ms: {top} is between the two rows, with the small step that the spring takes past the end");
    }
    assert!(plate.at(after(pick, 40)).top < plate.at(after(pick, 100)).top, "it is on its way down, not already there");
    let end = after(pick, 3000);
    assert!(plate.settled(end), "it comes to rest");
    assert_eq!(plate.drawn(end), row(160.0), "exactly under the new row");
    assert!(!plate.wants_frame(end), "and asks for no frame there");
}

#[test]
fn a_second_pick_before_the_first_has_ended_turns_the_plate_where_it_is_and_at_the_speed_it_has() {
    let start = Instant::now();
    let rest = resting(96.0, start);
    let first = after(start, 1000);
    let going = Plate::follow(Some(rest), Some((2, row(160.0))), first).expect("a plate");

    // 60 ms into the first glide the person picks the row below the new one.
    let turn = after(first, 60);
    let here = going.at(turn).top;
    assert!(here > 96.0 && here < 160.0, "the first glide is on its way: {here}");
    let turned = Plate::follow(Some(going), Some((3, row(224.0))), turn).expect("a plate");
    assert_eq!(turned.tab, 3);
    assert_eq!(turned.at(turn).top, here, "no jump: it goes on from where it is");
    assert!(!turned.settled(turn));
    // It keeps the speed of the first glide: a plate that began from rest at the same place is behind it after 30 ms.
    let from_rest = rail(here, 224.0, turn, after(turn, 30));
    assert!(turned.at(after(turn, 30)).top > from_rest + 0.5, "{} against {from_rest}", turned.at(after(turn, 30)).top);
    let end = after(turn, 3000);
    assert!(turned.settled(end));
    assert_eq!(turned.drawn(end), row(224.0), "it ends under the row picked last, and never stopped at the first");
}

#[test]
fn a_row_that_the_layout_moved_takes_a_plate_at_rest_with_it_at_once() {
    let start = Instant::now();
    let rest = resting(96.0, start);
    // A heading above it folds: the same tab's row is 64 points higher.
    let now = after(start, 5);
    let moved = Plate::follow(Some(rest), Some((1, row(32.0))), now).expect("the row is still in front");
    assert_eq!(moved.at(now), row(32.0), "the plate is at the row in the same frame, and has not glided to it");
    assert_eq!(moved.drawn(now), row(32.0));
    assert!(moved.settled(now) && !moved.wants_frame(now), "and it is at rest there");
    // The same for a row that is put lower: a heading opens, a tab is put back above it.
    let lower = Plate::follow(Some(moved), Some((1, row(128.0))), after(now, 5)).expect("a plate");
    assert_eq!(lower.at(after(now, 5)), row(128.0));
}

#[test]
fn a_layout_change_in_the_middle_of_a_glide_moves_the_whole_glide_by_the_distance_and_does_not_glide_for_it() {
    let start = Instant::now();
    let rest = resting(96.0, start);
    let pick = after(start, 1000);
    let going = Plate::follow(Some(rest), Some((2, row(160.0))), pick).expect("a plate");

    // 50 ms in, a tab above the new row closes (no picture of it is left): the row is 32 points higher.
    let change = after(pick, 50);
    let shifted = Plate::follow(Some(going), Some((2, row(128.0))), change).expect("a plate");
    assert_eq!(shifted.tab, 2);
    for ms in [0, 10, 30, 60, 90, 150, 400] {
        let at = after(change, ms);
        let (was, now) = (going.at(at), shifted.at(at));
        assert!((now.top - (was.top - 32.0)).abs() < 1e-3, "{ms} ms after the change: {} against {} less 32", now.top, was.top);
        assert_eq!(now.height, was.height, "the height did not change");
    }
    let end = after(change, 3000);
    assert!(shifted.settled(end));
    assert_eq!(shifted.drawn(end), row(128.0), "it ends under the row where the layout has put it, not where the pick found it");
    // A frame that says the same thing again changes nothing.
    let again = Plate::follow(Some(shifted), Some((2, row(128.0))), after(change, 20)).expect("a plate");
    assert_eq!(again.at(after(change, 70)), shifted.at(after(change, 70)));
}

#[test]
fn a_row_that_the_layout_moves_a_little_each_frame_keeps_the_plate_on_the_same_glide() {
    // A tab that was closed narrows over 160 ms and the rows under it come up with it: the row of the next tab in front moves a little in every frame.
    let start = Instant::now();
    let rest = resting(96.0, start);
    let pick = after(start, 1000);
    let mut plate = Plate::follow(Some(rest), Some((2, row(128.0))), pick).expect("a plate");
    let mut top = 128.0;
    for ms in (16..=160).step_by(16) {
        top = 128.0 - 32.0 * (ms as f32 / 160.0);
        plate = Plate::follow(Some(plate), Some((2, row(top))), after(pick, ms)).expect("a plate");
    }
    assert_eq!(top, 96.0);
    // The plate began at 96 and the row came to 96: the plate has never had to go anywhere.
    for ms in [160, 200, 300, 600] {
        assert!((plate.at(after(pick, ms)).top - 96.0).abs() < 2.5, "{ms} ms: {}", plate.at(after(pick, ms)).top);
    }
    assert_eq!(plate.drawn(after(pick, 4000)), row(96.0));
}

#[test]
fn a_row_that_is_gone_has_no_plate_and_the_plate_that_comes_back_is_at_rest_under_its_row() {
    let start = Instant::now();
    let rest = resting(96.0, start);
    assert_eq!(Plate::follow(Some(rest), None, after(start, 10)), None, "its heading is folded away, or the tab is gone");
    assert_eq!(Plate::follow(None, None, start), None, "no tab is in front");
    let back = Plate::follow(None, Some((1, row(160.0))), after(start, 2000)).expect("a plate");
    assert_eq!(back.at(after(start, 2000)), row(160.0), "it does not come from where the old plate was");
    assert!(back.settled(after(start, 2000)));
}

#[test]
fn a_pick_between_rows_of_different_heights_takes_the_height_on_the_way() {
    let start = Instant::now();
    let rest = resting(96.0, start);
    let pick = after(start, 1000);
    // The eye's row is 46 points high.
    let plate = Plate::follow(Some(rest), Some((2, Spot::new(160.0, 46.0))), pick).expect("a plate");
    assert_eq!(plate.at(pick).height, 32.0);
    let half = plate.at(after(pick, 40)).height;
    assert!(half > 32.0 && half < 47.0, "on its way to the taller row: {half}");
    assert_eq!(plate.drawn(after(pick, 3000)), Spot::new(160.0, 46.0));
}

#[test]
fn a_plate_is_kept_inside_what_the_list_holds() {
    assert_eq!(within(row(148.0), 180.0), row(148.0), "a plate that is inside is as it is");
    assert_eq!(within(row(150.0), 180.0), row(148.0), "past the last row it is put back, so the list is not made longer by it");
    assert_eq!(within(row(-3.0), 180.0), row(0.0), "and above the first");
    assert_eq!(within(row(5.0), 20.0), Spot::new(0.0, 20.0), "a list shorter than a row shortens it");
    assert_eq!(within(row(5.0), 0.0), Spot::new(0.0, 0.0));
}
