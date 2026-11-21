//! The numbers of Rex's own window for the zone of the tab list (his A1044a-b of 2026-11-21, rule 18: the shape of the app follows Rex), each one the test that was red before the number
//! went in: the one time and curve of everything that moves with the list's edge, the swipe's travel and its slope, and the glide of the window's top buttons under the pointer. The
//! numbers were read from Rex's code and are set here as Cursio's own. No window: the numbers themselves; the window's side of each is read where the window is
//! (`workspace::list_curve_tests`, `workspace::sidebar_hide_tests`, `workspace::chrome_pill_tests::rex_numbers`).

use super::reveal::{COME, GO, Glide};
use super::swipe::{Ask, Hand, MOSTLY, Phase, Rules, Swipe, TRAVEL};
use crate::design::motion::{Curve, SIDEBAR};
use std::time::{Duration, Instant};

fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}

// ---- the list: one curve, one time -------------------------------------------------------------------------------------------------------------

#[test]
fn the_list_takes_300_ms_on_the_curve_that_opens_and_shuts_and_everything_at_its_edge_takes_the_same() {
    assert_eq!((SIDEBAR.time, SIDEBAR.curve), (ms(300), Curve::OUT_STRONG), "the table's row for the list");
    assert_eq!(crate::widgets::MOTION, SIDEBAR.time, "what the panes, the drawer and the panel at the edge wait for is the list's own time");
    // The curve settles: most of the way is done by the middle of the time, and the end is exact.
    assert!(SIDEBAR.curve.at(0.5) > 0.85);
    assert_eq!(SIDEBAR.curve.at(1.0), 1.0);
}

// ---- the swipe -------------------------------------------------------------------------------------------------------------------------------

/// A gesture of `total` points along and `across` across, in four events from the window's edge to a hidden list, ended by a lift that moves nothing (four, so that every number
/// the tests use is a sum of quarters that a float holds exactly).
fn swipe(total: f32, across: f32) -> Option<Ask> {
    let rules = Rules { need_alt: false, list_shown: false, list_width: 260.0, here: true };
    let hand = |phase, dx, dy| Hand { phase, precise: true, dx, dy, x: 6.0, alt: false };
    let mut reader = Swipe::default();
    reader.hear(hand(Phase::Started, 0.0, 0.0), rules);
    for _ in 0..4 {
        reader.hear(hand(Phase::Moved, total / 4.0, across / 4.0), rules);
    }
    reader.hear(hand(Phase::Ended, 0.0, 0.0), rules)
}

#[test]
fn fifty_points_along_and_thirty_across_is_a_swipe_and_forty_along_is_not() {
    assert_eq!((TRAVEL, MOSTLY), (44.0, 1.6), "Rex's swipe: 44 points along, and level within 1.6 to 1");
    assert_eq!(swipe(50.0, 30.0), Some(Ask::Show), "50 along and 30 across: past 44, and 1.67 to 1");
    assert_eq!(swipe(40.0, 0.0), None, "40 along is short of the 44");
    assert_eq!(swipe(44.0, 0.0), Some(Ask::Show), "44 is enough");
    assert_eq!(swipe(43.0, 0.0), None, "and 43 is not");
}

#[test]
fn the_slope_of_a_swipe_is_one_and_six_tenths_to_one() {
    assert_eq!(swipe(80.0, 45.0), Some(Ask::Show), "80 along and 45 across is 1.78 to 1: level enough");
    assert_eq!(swipe(80.0, -45.0), Some(Ask::Show), "up or down makes no difference");
    assert_eq!(swipe(80.0, 60.0), None, "80 along and 60 across is 1.33 to 1: a diagonal");
    assert_eq!(swipe(80.0, -60.0), None);
}

// ---- the window's top buttons -------------------------------------------------------------------------------------------------------------------

#[test]
fn the_top_buttons_come_in_120_ms_and_go_in_120_ms() {
    let t0 = Instant::now();
    assert_eq!((COME.time, GO.time), (ms(120), ms(120)));
    let coming = Glide::new(0.0, 1.0, t0);
    assert!(!coming.over(t0 + ms(119)) && coming.over(t0 + ms(120)), "the way in is over at 120 ms and not before");
    assert_eq!(coming.at(t0 + ms(120)), 1.0, "all in, to the last bit");
    let going = Glide::new(1.0, 0.0, t0);
    assert!(!going.over(t0 + ms(119)) && going.over(t0 + ms(120)), "the way out is over at 120 ms and not before");
    assert_eq!(going.at(t0 + ms(120)), 0.0, "all out, to the last bit");
    // An ease-out coming in (quick at first) and an ease-in going out (slow at first): at the middle of the time the way in is more than half done and the way out less than half.
    assert!(coming.at(t0 + ms(60)) > 0.6, "{}", coming.at(t0 + ms(60)));
    assert!(going.at(t0 + ms(60)) > 0.6, "still mostly in half way through its going: {}", going.at(t0 + ms(60)));
}
