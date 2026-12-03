//! The clock of a scene program, driven by moments given by hand (the stand-in for the window's clock).

use super::*;

#[test]
fn the_first_frame_is_at_once_at_time_nought_and_the_next_when_a_period_has_gone() {
    let mut clock = Clock::new(30.0);
    let first = clock.tick(100.0).expect("the first frame is due at once");
    assert_eq!((first.time, first.frame), (0.0, 0));
    assert!(clock.tick(100.01).is_none(), "ten thousandths into the period is not yet");
    let second = clock.tick(100.0 + 1.0 / 30.0).expect("a period on");
    assert_eq!(second.frame, 1);
    assert!((second.time - 1.0 / 30.0).abs() < 1e-6 && (second.dt - 1.0 / 30.0).abs() < 1e-6);
}

#[test]
fn a_frame_a_hair_early_is_on_time_and_one_that_is_much_earlier_is_not_due() {
    let mut clock = Clock::new(60.0);
    clock.tick(0.0).expect("first");
    assert!(clock.tick(0.0166 * 0.8).is_none(), "a fifth of a period early");
    assert!(clock.tick(0.0166 * 0.95).is_some(), "a twentieth of a period early is on time");
}

#[test]
fn a_late_frame_is_told_how_late_it_was_but_never_more_than_the_longest_step() {
    let mut clock = Clock::new(30.0);
    clock.tick(0.0).expect("first");
    let late = clock.tick(0.07).expect("due");
    assert!((late.dt - 0.07).abs() < 1e-6 && (late.time - 0.07).abs() < 1e-6, "the step is what the window waited");
    let after_a_minute = clock.tick(60.0).expect("due");
    assert_eq!(after_a_minute.dt, MOST_STEP, "a minute away is one longest step, not a minute of motion");
    assert!((after_a_minute.time - (0.07 + MOST_STEP)).abs() < 1e-6);
}

#[test]
fn the_time_a_scene_did_not_run_is_not_counted_and_the_first_frame_after_a_rest_takes_one_period() {
    let mut clock = Clock::new(30.0);
    clock.tick(0.0).expect("first");
    let before = clock.tick(1.0 / 30.0).expect("second");
    clock.rest();
    assert!((clock.wait(500.0)) == 0.0, "after a rest a frame is due at once");
    let after = clock.tick(500.0).expect("the first frame after the rest");
    assert_eq!(after.frame, before.frame + 1, "the frames go on counting");
    assert!((after.dt - 1.0 / 30.0).abs() < 1e-6 && (after.time - before.time - 1.0 / 30.0).abs() < 1e-6, "one period went by for the scene, not the minutes the window was away");
}

#[test]
fn a_program_whose_textures_were_made_again_is_told_its_next_frame_is_the_first_and_the_time_goes_on() {
    let mut clock = Clock::new(30.0);
    clock.tick(0.0).expect("first");
    let second = clock.tick(1.0 / 30.0).expect("second");
    clock.begin_again();
    let after = clock.tick(2.0 / 30.0).expect("a period on");
    assert_eq!(after.frame, 0, "the frame count starts again");
    assert!((after.time - second.time).abs() < 1e-6, "the scene's seconds are not set back");
    assert_eq!(clock.tick(3.0 / 30.0).expect("next").frame, 1);
}

#[test]
fn the_wait_is_what_is_left_of_the_period() {
    let mut clock = Clock::new(30.0);
    assert_eq!(clock.wait(10.0), 0.0, "no frame drawn yet");
    clock.tick(10.0).expect("first");
    assert!((clock.wait(10.01) - (1.0 / 30.0 - 0.01)).abs() < 1e-5);
    assert_eq!(clock.wait(11.0), 0.0, "a frame that is late is due now");
}

#[test]
fn a_rate_outside_one_to_sixty_is_held_to_it() {
    assert_eq!(Clock::new(0.0).period, 1.0);
    assert_eq!(Clock::new(500.0).period, 1.0 / 60.0);
}

#[test]
fn a_calm_scene_goes_at_half_the_pace_with_its_frames_as_often_as_before() {
    let mut clock = Clock::new(30.0);
    clock.set_pace(0.5);
    clock.tick(0.0).expect("first");
    let second = clock.tick(1.0 / 30.0).expect("a period on is a frame, calm or not");
    assert!((second.dt - 1.0 / 60.0).abs() < 1e-6 && (second.time - 1.0 / 60.0).abs() < 1e-6, "half a period of the scene's own time: {second:?}");
    let third = clock.tick(2.0 / 30.0).expect("and the next");
    assert!((third.time - 2.0 / 60.0).abs() < 1e-6, "{third:?}");
    clock.set_pace(1.0);
    let fourth = clock.tick(3.0 / 30.0).expect("back at the normal pace");
    assert!((fourth.time - (2.0 / 60.0 + 1.0 / 30.0)).abs() < 1e-6, "{fourth:?}");
}
