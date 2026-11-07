//! The ticks of the strip as numbers (`history_rail/ticks.rs`, build167, the owner's A613): how long each is for the one that is lit, as Cursor's strip was measured on his
//! picture, and how a change of length glides. No window is drawn here; the strip drawn is `window_tests/history_rail.rs`.

use crate::chat_ui::history_rail::*;
use crate::design::motion::FOLLOW;
use std::time::{Duration, Instant};

/// Cursor's ticks, read from the owner's picture (`06_message_rail_tip.png`): with the lit tick the sixth of ten and the pointer a little above its middle, going up the ticks
/// were 15, 10.5, 8.5, 6.5 and 6 long and going down 13.5, 9.5, 7.5 and 6.
const MEASURED: [f32; 10] = [6.0, 6.5, 8.5, 10.5, 15.0, 19.0, 13.5, 9.5, 7.5, 6.0];

#[test]
fn the_ticks_round_the_lit_one_are_as_long_as_cursors_were_measured() {
    assert_eq!(lengths(10, Some(Lighted { tick: 5, above: true })), MEASURED);
}

#[test]
fn a_pointer_in_the_lower_half_of_the_lit_tick_makes_the_same_bump_the_other_way_up() {
    let mirrored: Vec<f32> = MEASURED.iter().rev().copied().collect();
    assert_eq!(lengths(10, Some(Lighted { tick: 4, above: false })), mirrored);
}

#[test]
fn the_growth_is_a_table_of_the_distance_in_ticks_and_the_side_of_the_pointer() {
    let near: Vec<f32> = (0..7).map(|away| grown(away, true)).collect();
    let far: Vec<f32> = (0..7).map(|away| grown(away, false)).collect();
    assert_eq!(near, [19.0, 15.0, 10.5, 8.5, 6.5, 6.0, 6.0], "on the side that the pointer is on");
    assert_eq!(far, [19.0, 13.5, 9.5, 7.5, 6.0, 6.0, 6.0], "on the other side");
    assert_eq!(grown(40, true), REST, "a tick far from the lit one is at rest");
}

#[test]
fn the_ticks_are_ten_apart_two_thick_six_long_at_rest_and_nineteen_lit() {
    assert_eq!((PITCH, THICK, REST, PEAK), (10.0, 2.0, 6.0, 19.0));
    let top = grown(0, true);
    assert!(top / REST > 3.1 && top / REST < 3.3, "the top of the bump is 3.2 times the rest length: {}", top / REST);
}

#[test]
fn with_nothing_lit_every_tick_is_at_rest_and_the_lit_one_is_nineteen_at_either_end_too() {
    assert_eq!(lengths(31, None), vec![REST; 31]);
    assert_eq!(lengths(31, Some(Lighted { tick: 0, above: true }))[0], PEAK);
    assert_eq!(lengths(31, Some(Lighted { tick: 30, above: false }))[30], PEAK);
    assert!(lengths(0, Some(Lighted { tick: 0, above: true })).is_empty(), "no ticks, no lengths");
}

#[test]
fn only_about_four_ticks_each_way_grow_and_the_rest_of_a_stack_of_31_stays_at_rest() {
    let long = lengths(31, Some(Lighted { tick: 15, above: true }));
    let grown_ticks: Vec<usize> = (0..31).filter(|&k| long[k] > REST).collect();
    assert_eq!(grown_ticks, (11..=18).collect::<Vec<_>>(), "four above the lit one and three below it, as measured: {long:?}");
    assert!(long[..10].iter().chain(&long[21..]).all(|&len| len == REST), "{long:?}");
}

// ---- the glide ---------------------------------------------------------------------------------------------------------------------

#[test]
fn lengths_glide_to_the_ones_wanted_in_a_hundred_milliseconds_out_cubic() {
    assert_eq!(FOLLOW.time, Duration::from_millis(100), "the stand-in for what Cursor's own motion is, which a still picture does not say");
    let (t0, mut growth) = (Instant::now(), Growth::default());
    let (rest, lit) = (lengths(10, None), lengths(10, Some(Lighted { tick: 5, above: true })));
    // The first frame has nothing to glide from: the lengths that are wanted.
    assert_eq!(growth.at(&rest, true, t0), (rest.clone(), false));
    // The pointer comes: it begins from where the ticks are.
    let (begin, on_its_way) = growth.at(&lit, true, t0);
    assert_eq!(begin, rest);
    assert!(on_its_way);
    // Half the time gone: each tick is the curve's share of the way.
    let (half, on_its_way) = growth.at(&lit, true, t0 + Duration::from_millis(50));
    let way = FOLLOW.curve.at(0.5);
    assert!(way > 0.5 && way < 1.0, "out-cubic is quick at the start: {way}");
    for k in 0..10 {
        assert!((half[k] - (rest[k] + (lit[k] - rest[k]) * way)).abs() < 1e-4, "tick {k}: {} for {}", half[k], rest[k] + (lit[k] - rest[k]) * way);
    }
    assert!(on_its_way);
    // At 100 ms the lengths are the ones wanted, exactly, and nothing asks for a frame any more.
    let (done, on_its_way) = growth.at(&lit, true, t0 + Duration::from_millis(100));
    assert_eq!((done, on_its_way), (lit.clone(), false));
    assert_eq!(growth.at(&lit, true, t0 + Duration::from_secs(5)), (lit, false), "and they stay");
}

#[test]
fn a_change_of_mind_in_the_middle_of_a_glide_goes_on_from_where_the_ticks_are() {
    let (t0, mut growth) = (Instant::now(), Growth::default());
    let (rest, lit, other) = (lengths(10, None), lengths(10, Some(Lighted { tick: 5, above: true })), lengths(10, Some(Lighted { tick: 2, above: true })));
    growth.at(&rest, true, t0);
    growth.at(&lit, true, t0);
    let (midway, _) = growth.at(&lit, true, t0 + Duration::from_millis(40));
    // Told another bump 40 ms in: the first frame of it is where the ticks were, and not a jump to the old end or to the new one.
    let (turned, on_its_way) = growth.at(&other, true, t0 + Duration::from_millis(40));
    assert_eq!(turned, midway, "no jump behind the pointer");
    assert!(on_its_way);
    let (end, on_its_way) = growth.at(&other, true, t0 + Duration::from_millis(140));
    assert_eq!((end, on_its_way), (other, false));
}

#[test]
fn where_no_motion_is_wanted_or_the_number_of_ticks_changes_the_lengths_are_the_ones_asked_for_at_once() {
    let (t0, mut growth) = (Instant::now(), Growth::default());
    let (rest, lit) = (lengths(10, None), lengths(10, Some(Lighted { tick: 5, above: true })));
    growth.at(&rest, true, t0);
    assert_eq!(growth.at(&lit, false, t0), (lit.clone(), false), "no motion: at once");
    // The next one begins from what is drawn (the lit lengths), and nothing is left of a glide that was cut short: it goes to rest from there.
    assert_eq!(growth.at(&rest, true, t0), (lit.clone(), true), "and the next one begins from what is drawn");
    assert_eq!(growth.at(&rest, true, t0 + Duration::from_millis(100)), (rest.clone(), false), "and ends where it was asked to");
    // A message came: the stack has another number of ticks and there is no way from one list to the other.
    let more = lengths(11, Some(Lighted { tick: 5, above: true }));
    assert_eq!(growth.at(&more, true, t0), (more, false));
}
