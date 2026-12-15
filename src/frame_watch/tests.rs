//! What a look at a window finds, and what the log says of it (b945): the decisions of `frame_watch` as plain functions, in every build. The watch
//! over a window of the test platform, with its clock, is in `window_tests.rs`.

use super::*;

#[test]
fn a_window_that_can_be_seen_and_drew_no_frame_is_stalled_and_one_that_cannot_be_seen_never_is() {
    assert_eq!(found(true, 0, 0), Look::Stalled);
    assert_eq!(found(true, 0, 1), Look::Stalled, "a nudge that did not hold is looked at again");
    // Covered, minimised, on another Space or on a display that is asleep: not drawn on purpose, so never a stall.
    assert_eq!(found(false, 0, 0), Look::Quiet);
    assert_eq!(found(false, 0, 1), Look::Quiet);
    assert_eq!(found(false, 3, 1), Look::Quiet);
}

#[test]
fn a_window_that_drew_is_quiet_and_one_that_drew_after_a_nudge_says_so() {
    assert_eq!(found(true, 1, 0), Look::Quiet);
    assert_eq!(found(true, 600, 0), Look::Quiet);
    assert_eq!(found(true, 1, 1), Look::Drew);
}

#[test]
fn the_log_says_what_was_seen_how_long_after_what_and_that_the_window_was_nudged() {
    let half = Duration::from_millis(500);
    let two = Duration::from_millis(2000);
    assert_eq!(
        told(Look::Stalled, Cause::Woke, half, 0).as_deref(),
        Some("no frame was drawn in the 500 ms after the Mac woke, and the window is visible: nudged it to draw (1 of 2)")
    );
    assert_eq!(
        told(Look::Stalled, Cause::Display, two, 1).as_deref(),
        Some("still no frame in the 2000 ms after a display changed: nudged it again (2 of 2)")
    );
    assert_eq!(
        told(Look::Drew, Cause::Shown, two, 1).as_deref(),
        Some("a frame was drawn again after the nudge, 2000 ms after the window became visible")
    );
    assert_eq!(told(Look::Quiet, Cause::Woke, half, 0), None, "a window that draws leaves nothing in the log");
}

#[test]
fn a_line_of_the_log_is_one_short_line_with_none_of_a_persons_words() {
    for look in [Look::Stalled, Look::Drew] {
        for cause in [Cause::Woke, Cause::Display, Cause::Shown, Cause::Dropped] {
            for (nudged, at) in LOOKS.into_iter().enumerate() {
                let line = told(look, cause, at, nudged).expect("a line");
                assert!(line.len() < 160 && !line.contains('\n'), "{line}");
                assert_eq!(crate::window_log::tidy(&line, 480), line, "the log would change it");
            }
        }
    }
}

#[test]
fn the_probe_is_armed_again_after_the_first_nudge_with_room_for_the_second_look_to_see_a_link() {
    assert_eq!(LOOKS, [Duration::from_millis(500), Duration::from_millis(2000)]);
    // A link that runs ticks every 8 to 17 ms: the probe is armed 250 ms after the first look and has more than a second before the second.
    assert!(LOOKS[0] + AFTER_NUDGE + Duration::from_millis(1000) <= LOOKS[1]);
}

#[test]
fn a_drop_is_a_cause_only_when_it_carried_files() {
    assert!(!drop_is_cause(0), "a drop of nothing changes nothing on the screen: a window that stands as it was after it is no window that stopped");
    assert!(drop_is_cause(1) && drop_is_cause(20));
}

#[test]
fn each_cause_is_told_apart_in_the_log_and_a_drop_is_looked_at_as_the_others_are() {
    let causes = [Cause::Woke, Cause::Display, Cause::Shown, Cause::Dropped];
    for (nudged, at) in LOOKS.into_iter().enumerate() {
        let lines: Vec<String> = causes.iter().map(|cause| told(Look::Stalled, *cause, at, nudged).expect("a line")).collect();
        for (one, line) in lines.iter().enumerate() {
            assert!(lines.iter().skip(one + 1).all(|other| other != line), "{line}");
        }
    }
    // What a look finds does not depend on the cause: a window that can be seen and drew nothing after a drop is stalled as it is after a wake.
    assert_eq!(found(true, 0, 0), Look::Stalled);
}
