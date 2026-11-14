//! The pull that keeps the rail out, as numbers (`pull.rs`): which press is a drag and which a pull, how the plate and the bell share the hand's way, what
//! letting go does to the pin, when the trackpad taps, and how long the way back takes.

use super::pull::*;
use super::Side;
use std::time::{Duration, Instant};

#[test]
fn a_press_that_has_not_gone_five_points_is_a_click_and_neither_a_drag_nor_a_pull() {
    assert_eq!(gesture(0.0, 0.0), None);
    assert_eq!(gesture(3.0, 3.9), None, "4.9 points");
    assert_eq!(gesture(-3.0, -3.9), None);
    assert!(gesture(5.0, 0.0).is_some() && gesture(0.0, -5.0).is_some());
    assert_eq!(COUNTS_AT, 5.0, "the drag has counted from five points since the rail could be taken");
}

#[test]
fn a_move_mostly_along_the_edge_is_the_drag_and_a_move_mostly_across_it_is_a_pull() {
    // (across the edge, along it) as the pointer has gone.
    let along = [(0.0, 10.0), (0.0, -10.0), (4.0, 20.0), (-6.0, 7.0), (5.0, 5.0), (-5.0, 5.0), (0.0, 5.0), (30.0, -31.0)];
    for (across, along) in along {
        assert_eq!(gesture(across, along), Some(Gesture::Drag), "{across} across, {along} along");
    }
    let across = [(10.0, 0.0), (-10.0, 0.0), (20.0, 4.0), (7.0, -6.0), (-7.0, 6.0), (5.0, 0.0), (31.0, 30.0)];
    for (across, along) in across {
        assert_eq!(gesture(across, along), Some(Gesture::Pull), "{across} across, {along} along");
    }
}

#[test]
fn a_hand_that_goes_exactly_as_far_one_way_as_the_other_drags_as_it_did_before_there_was_a_pull() {
    for step in [5.0, 6.0, 40.0] {
        assert_eq!(gesture(step, step), Some(Gesture::Drag), "{step}");
        assert_eq!(gesture(-step, step), Some(Gesture::Drag), "{step}");
    }
}

#[test]
fn the_pull_is_the_way_the_hand_has_gone_from_the_edge_and_is_nothing_for_a_hand_that_goes_back_to_it() {
    assert_eq!(travel(Side::Left, 20.0, 80.0), 60.0);
    assert_eq!(travel(Side::Right, 1420.0, 1360.0), 60.0);
    assert_eq!(travel(Side::Left, 20.0, 5.0), 0.0, "toward the left edge, from the left edge");
    assert_eq!(travel(Side::Right, 1420.0, 1430.0), 0.0, "toward the right edge, from the right edge");
    assert_eq!(travel(Side::Left, 20.0, 20.0), 0.0);
}

#[test]
fn the_plate_follows_the_hand_by_a_third_and_the_bell_goes_the_rest_of_the_way() {
    for travel in [0.0, 6.0, 30.0, 60.0, THRESHOLD, 100.0, LIMIT] {
        let pull = Pull { travel, level: 400.0 };
        assert!((pull.shift() - travel / 3.0).abs() < 1e-9, "{travel}: the plate goes a third of it");
        assert!((pull.shift() + pull.reach() - travel).abs() < 1e-9, "{travel}: the bell's tip is where the hand is");
        assert!(pull.reach() >= 2.0 * pull.shift() - 1e-9, "{travel}: the bell goes twice as far as the plate");
    }
}

#[test]
fn a_pull_is_shown_no_further_than_the_limit_and_a_negative_one_is_not_shown() {
    let far = Pull { travel: 5.0 * LIMIT, level: 0.0 };
    assert!((far.shift() + far.reach() - LIMIT).abs() < 1e-9);
    let negative = Pull { travel: -20.0, level: 0.0 };
    assert_eq!((negative.shift(), negative.reach()), (0.0, 0.0));
    const { assert!(LIMIT >= 2.0 * THRESHOLD, "the pull is seen to be past the threshold before it stops following") };
}

#[test]
fn letting_go_past_the_threshold_pins_the_rail_and_the_same_again_gives_it_back() {
    assert_eq!(release(THRESHOLD, false), Release::Pin);
    assert_eq!(release(THRESHOLD + 30.0, false), Release::Pin);
    assert_eq!(release(THRESHOLD, true), Release::Unpin);
    assert_eq!(release(THRESHOLD - 0.5, false), Release::Back);
    assert_eq!(release(THRESHOLD - 0.5, true), Release::Back);
    assert_eq!(release(0.0, true), Release::Back);
    // What the pin is after each, from either state.
    assert!(Release::Pin.pinned(false) && Release::Pin.pinned(true));
    assert!(!Release::Unpin.pinned(false) && !Release::Unpin.pinned(true));
    assert!(!Release::Back.pinned(false) && Release::Back.pinned(true), "a pull that did not count leaves the pin as it was");
    // Pulling twice puts it back where it was.
    let once = release(100.0, false).pinned(false);
    let twice = release(100.0, once).pinned(once);
    assert!(once && !twice);
}

#[test]
fn a_press_on_a_quiet_place_gives_a_pinned_rail_back_to_its_rest_and_does_nothing_to_a_free_one() {
    assert_eq!(press(true), Some(Release::Unpin));
    assert_eq!(press(false), None);
    assert!(press(true).is_some_and(|release| !release.pinned(true)), "the rail is free after it");
    assert_eq!(press(true).and_then(Release::tap), Some(Tap::Unpinned), "and the hand is told, as at the unpin of a pull");
}

#[test]
fn the_trackpad_taps_where_the_pull_comes_to_the_threshold_at_the_pin_and_at_the_unpin_and_nowhere_else() {
    assert_eq!(crossing(THRESHOLD - 1.0, THRESHOLD), Some(Tap::Threshold));
    assert_eq!(crossing(0.0, 2.0 * THRESHOLD), Some(Tap::Threshold), "a hand that jumps over it between two looks");
    assert_eq!(crossing(10.0, 30.0), None);
    assert_eq!(crossing(THRESHOLD, THRESHOLD + 20.0), None, "already past it");
    assert_eq!(crossing(THRESHOLD + 20.0, THRESHOLD - 1.0), None, "going back under it is not felt");
    // Over it again after going back under it: the hand is told again.
    assert_eq!(crossing(THRESHOLD - 1.0, THRESHOLD + 1.0), Some(Tap::Threshold));
    assert_eq!(Release::Pin.tap(), Some(Tap::Pinned));
    assert_eq!(Release::Unpin.tap(), Some(Tap::Unpinned));
    assert_eq!(Release::Back.tap(), None);
    // A script reads the taps in the rail's report, a word each.
    let words: Vec<&str> = [Tap::Threshold, Tap::Pinned, Tap::Unpinned].iter().map(|tap| tap.word()).collect();
    assert_eq!(words, ["threshold", "pinned", "unpinned"]);
}

#[test]
fn a_pull_that_did_not_count_springs_back_in_about_a_quarter_of_a_second_and_does_not_swing_past_the_edge() {
    let began = Instant::now();
    let from = THRESHOLD - 1.0;
    let way = back(from, began);
    assert_eq!(way.after(Duration::ZERO)[0], from as f32, "it begins where the hand let go");
    let run = way.run();
    assert!(run >= Duration::from_millis(150) && run <= Duration::from_millis(300), "it takes {run:?}");
    assert!(way.after(run)[0].abs() <= 0.11, "and it is back at the end of it: {}", way.after(run)[0]);
    let mut last = f32::MAX;
    for ms in (0..=run.as_millis() as u64).step_by(10) {
        let at = way.after(Duration::from_millis(ms))[0];
        assert!(at <= last + 0.001, "{ms} ms: it only goes back ({at} after {last})");
        assert!(at >= -0.5, "{ms} ms: it does not swing past the edge ({at})");
        last = at;
    }
}
