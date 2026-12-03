//! The rows that tell a program what the Thread behind it is doing: where each state lands, that nothing else of the numbers is touched, and how the helpers' count comes and goes.

use super::*;

fn everything() -> Work {
    Work { busy: true, pace: 3, waiting: true, making: true, trouble: true, helpers: 2 }
}

#[test]
fn each_state_lands_in_its_own_place_and_row_zero_is_left_to_the_message_box() {
    let mut params = [0.0; 16];
    params[..4].copy_from_slice(&[0.25, 0.0, 0.75, 0.1]);
    params[10..].fill(7.0);
    let mut rows = Rows::default();
    // Long steps bring the helpers to their whole.
    for _ in 0..4 {
        rows.write(&everything(), 1.0, &mut params);
    }
    assert_eq!(&params[..4], &[0.25, 0.0, 0.75, 0.1], "the box is not touched");
    assert_eq!(&params[4..10], &[1.0, 3.0, 1.0, 1.0, 1.0, 2.0], "busy, pace, waiting, making, trouble and helpers, in that order");
    assert!(params[10..].iter().all(|n| *n == 7.0), "nothing past the two rows is touched");
}

#[test]
fn a_quiet_thread_writes_zeros_and_the_states_are_sharp_not_eased() {
    let mut params = [9.0; 16];
    let mut rows = Rows::default();
    rows.write(&Work::default(), 0.016, &mut params);
    assert_eq!(&params[4..10], &[0.0; 6]);
    rows.write(&Work { busy: true, ..Work::default() }, 0.016, &mut params);
    assert_eq!(params[4], 1.0, "a turn that runs is told at once, whole");
    rows.write(&Work::default(), 0.016, &mut params);
    assert_eq!(params[4], 0.0, "and the moment it ends");
}

#[test]
fn the_pace_and_the_helpers_are_never_told_past_what_the_window_counts() {
    let mut params = [0.0; 16];
    let mut rows = Rows::default();
    let wild = Work { pace: 200, helpers: 200, ..Work::default() };
    for _ in 0..200 {
        rows.write(&wild, 0.1, &mut params);
    }
    assert_eq!(params[5], f32::from(MOST_PACE));
    assert_eq!(params[9], f32::from(MOST_HELPERS));
}

#[test]
fn the_helpers_come_in_over_some_seconds_without_overshooting_and_go_out_more_slowly() {
    let mut params = [0.0; 16];
    let mut rows = Rows::default();
    let two = Work { helpers: 2, ..Work::default() };
    let mut last = 0.0;
    let mut came = None;
    for frame in 0..400 {
        rows.write(&two, 0.016, &mut params);
        assert!(params[9] >= last && params[9] <= 2.0, "it only rises and stops at its target: {} then {}", last, params[9]);
        if came.is_none() && params[9] >= 2.0 {
            came = Some(frame);
        }
        last = params[9];
    }
    let came = came.expect("the helpers come to their whole");
    assert!(came > 20, "not in a frame or two ({came} frames)");
    let mut went = None;
    for frame in 0..1000 {
        rows.write(&Work::default(), 0.016, &mut params);
        assert!(params[9] <= last, "it only falls");
        last = params[9];
        if went.is_none() && params[9] <= 0.0 {
            went = Some(frame);
        }
    }
    let went = went.expect("the helpers go in the end");
    assert!(went > came, "a school leaves more slowly than it comes ({went} frames against {came})");
}

#[test]
fn a_step_that_is_not_a_number_or_runs_backwards_changes_nothing() {
    let mut params = [0.0; 16];
    let mut rows = Rows::default();
    for bad in [f32::NAN, f32::INFINITY, -3.0] {
        rows.write(&Work { helpers: 3, ..Work::default() }, bad, &mut params);
        assert_eq!(rows.helpers(), 0.0, "{bad} seconds is no time at all");
    }
    rows.write(&Work { helpers: 3, ..Work::default() }, 1e9, &mut params);
    assert!(rows.helpers() > 0.0 && rows.helpers() <= 1.0, "and a very long step is cut at a second: {}", rows.helpers());
}
