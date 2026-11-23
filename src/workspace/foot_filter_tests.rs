//! The pill of the foot (`b3342`) as a function of the clock: how wide it is from rest to all the room of the foot, and what turning it round on its way does. No window; the
//! pictures are in `foot_filter_window_tests`.

use super::foot_filter::{EXPAND, Pill};
use super::*;
use std::time::Instant;

/// The moment that is this part of the time of the pill's move after `base`.
fn part(base: Instant, of: f32) -> Instant {
    base + EXPAND.mul_f32(of)
}

#[test]
fn a_pill_widens_quick_at_first_and_is_short_again_the_same_way() {
    let base = widgets::now();
    let mut pill = Pill::default();
    assert_eq!(pill.share(base), 0.0, "at rest it is short");
    pill.aim(true, base);
    assert_eq!(pill.share(base), 0.0, "the keyboard came and no time has gone by");
    let (early, late) = (pill.share(part(base, 0.25)), pill.share(part(base, 0.66)));
    assert!(0.0 < early && early < late && late < 1.0, "{early} then {late}");
    assert!(early > 0.25, "quick at first, not a straight line: {early}");
    assert_eq!(pill.share(part(base, 1.0)), 1.0);
    assert!(pill.wants_frame(part(base, 0.99)));
    assert!(!pill.wants_frame(part(base, 1.0)), "at its end it asks for no more frames");
    let gone = part(base, 4.0);
    pill.aim(false, gone);
    assert_eq!(pill.share(gone), 1.0);
    assert!(pill.share(part(gone, 0.5)) < 1.0);
    assert_eq!(pill.share(part(gone, 1.0)), 0.0);
}

#[test]
fn a_pill_that_is_turned_round_on_its_way_goes_back_from_where_it_is() {
    let base = widgets::now();
    let mut pill = Pill::default();
    pill.aim(true, base);
    let drawn = pill.share(part(base, 0.3));
    pill.aim(false, part(base, 0.3));
    assert_eq!(pill.share(part(base, 0.3)), drawn, "no jump when the keyboard goes again");
    assert!(pill.share(part(base, 0.5)) < drawn);
    assert_eq!(pill.share(part(base, 3.0)), 0.0);
    // The same aim again is no new move: the pill that is already going there is left alone.
    let mut going = Pill::default();
    going.aim(true, base);
    let before = going.share(part(base, 0.3));
    going.aim(true, part(base, 0.3));
    assert_eq!(going.share(part(base, 0.3)), before);
    assert_eq!(going.share(part(base, 1.0)), 1.0, "its time is counted from its first press");
}

#[test]
fn a_pill_that_may_not_move_is_where_it_is_going_at_once() {
    let base = widgets::now();
    let mut pill = Pill::default();
    pill.jump(true);
    assert_eq!(pill.share(base), 1.0);
    assert!(!pill.wants_frame(base));
    pill.jump(false);
    assert_eq!(pill.share(base), 0.0);
}
