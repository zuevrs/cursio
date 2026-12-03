use super::*;
use std::ffi::OsStr;

// The first of these came here from `widgets` with the function it tests.
#[test]
fn a_scripted_run_shows_no_motion_unless_it_was_asked_to() {
    assert!(shows_motion(false, false));
    assert!(!shows_motion(true, false));
    assert!(shows_motion(true, true));
}

#[test]
fn a_word_that_says_no_turns_the_motion_of_a_scripted_run_off_and_any_other_turns_it_on() {
    for off in [None, Some(""), Some("0"), Some("false"), Some("No"), Some(" off ")] {
        assert_eq!(parse_motion_mode(off), MotionMode::Off, "{off:?}");
    }
    for wall in [Some("1"), Some("true"), Some("yes"), Some("wall")] {
        assert_eq!(parse_motion_mode(wall), MotionMode::Wall, "{wall:?}");
    }
    assert_eq!(parse_motion_mode(Some(" step ")), MotionMode::Step);
}

#[test]
fn a_picture_kept_still_does_not_move_and_what_it_found_is_put_back_even_when_it_panics() {
    assert!(!still(moves), "nothing moves while a picture is kept still");
    let nested = still(|| still(|| HELD_STILL.with(std::cell::Cell::get)));
    assert!(nested);
    assert!(!HELD_STILL.with(std::cell::Cell::get), "the picture is let go when its work ends");
    let _ = std::panic::catch_unwind(|| still(|| panic!("the work of a picture failed")));
    assert!(!HELD_STILL.with(std::cell::Cell::get), "and when it ends in a panic");
}

#[test]
fn a_program_that_takes_no_pictures_without_a_screen_has_no_clock_that_stands_still_whatever_its_environment_says() {
    let (golden, kit_path) = (Some(OsStr::new("1")), Some(OsStr::new("/bin:/x/ui-kit/bin")));
    assert!(!is_deterministic(false, true, golden, kit_path), "the hand-stepped clock, the golden word and the design kit's folder are all of no matter");
    assert!(!is_deterministic(false, false, None, None));
}

#[test]
fn a_program_that_takes_pictures_has_a_clock_that_stands_still_for_a_hand_stepped_run_a_golden_check_and_the_design_kit() {
    assert!(is_deterministic(true, true, None, None), "stepping the motion clock by hand");
    assert!(is_deterministic(true, false, Some(OsStr::new("1")), None), "the golden check");
    assert!(is_deterministic(true, false, Some(OsStr::new("yes")), None), "any word that is not 0");
    assert!(is_deterministic(true, false, None, Some(OsStr::new("/bin:/x/ui-kit/bin"))), "the design kit's folder in the PATH");
    for none in [Some(OsStr::new("")), Some(OsStr::new("0")), None] {
        assert!(!is_deterministic(true, false, none, Some(OsStr::new("/usr/bin:/bin"))), "{none:?}");
    }
}
