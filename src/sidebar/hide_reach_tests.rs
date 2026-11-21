//! What the reach of a drawer changes in the one rule (`hide.rs`, `Reach`): the strip of the horizontal tabs is brought by the pointer anywhere in its row, kept for twelve points past it and put away by the very
//! move that takes the pointer further, where the list's drawer has its edge of six points, no margin and its 400 ms. All of it is arithmetic of a pointer, a moment and a clock, so none of it needs a window.
//! A point is given as `(how far from the edge, how far along it)`, as the strip's mirror gives it.

use super::hide::*;
use std::time::{Duration, Instant};

/// The row of the strip along the top in the comfortable look, and the twelve points past it that keep it.
const ROW: f32 = 46.0;
const MARGIN: f32 = 12.0;
/// A place along the edge, well inside it.
const ALONG: f32 = 500.0;

fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}

/// What the strip asks: its row is its width, the band that brings it is as deep as the row, twelve points more keep it, and it waits for nothing.
fn strip() -> Moment {
    Moment {
        width: ROW,
        top: 0.0,
        reach: Reach { edge: ROW, margin: MARGIN, leave: Duration::ZERO },
        free: true,
        pressed: false,
        held: false,
        covered: false,
    }
}

/// What the list's drawer asks, for the one test that sets the two side by side.
fn list() -> Moment {
    Moment { width: 280.0, top: 44.0, reach: Reach::LIST, ..strip() }
}

/// A strip that the pointer brought at `t0`.
fn brought(t0: Instant) -> Drawer {
    let mut drawer = Drawer::default();
    drawer.point(Some((20.0, ALONG)));
    assert!(drawer.settle(&strip(), t0), "the pointer in the row brings it");
    drawer
}

#[test]
fn the_list_keeps_the_numbers_it_always_had() {
    assert_eq!(Reach::LIST, Reach { edge: 6.0, margin: 0.0, leave: ms(400) });
    assert_eq!((EDGE, LEAVE), (6.0, ms(400)));
}

#[test]
fn the_strip_is_brought_by_the_pointer_anywhere_in_its_row_and_by_nothing_past_it() {
    let t0 = Instant::now();
    for (depth, along, up) in [
        (0.0, ALONG, true),
        (20.0, ALONG, true),
        (ROW - 0.1, ALONG, true),
        (ROW, ALONG, false),
        (ROW + MARGIN - 0.1, ALONG, false),
        (ROW + MARGIN, ALONG, false),
        (300.0, ALONG, false),
        (20.0, 0.0, true),
        (20.0, 1900.0, true),
    ] {
        let mut drawer = Drawer::default();
        drawer.point(Some((depth, along)));
        assert_eq!(drawer.settle(&strip(), t0), up, "a pointer {depth} points from the edge and {along} along it, with a row of {ROW}");
    }
}

#[test]
fn a_strip_the_pointer_brought_is_kept_for_twelve_points_past_its_row_and_goes_beyond_with_no_time_passed() {
    let t0 = Instant::now();
    let mut drawer = brought(t0);
    for depth in [0.0, 30.0, ROW - 0.1, ROW, ROW + 5.0, ROW + MARGIN - 0.1] {
        drawer.point(Some((depth, ALONG)));
        assert!(drawer.settle(&strip(), t0 + Duration::from_secs(60)), "{depth} points from the edge: in the row or in the margin, it is kept for as long as that is");
        assert_eq!(drawer.leaves_in(t0 + Duration::from_secs(60)), None, "no clock runs while it is kept");
    }
    drawer.point(Some((ROW + MARGIN, ALONG)));
    assert!(!drawer.settle(&strip(), t0 + Duration::from_secs(60)), "twelve points past the row: gone with the move that took the pointer there");
    assert_eq!(drawer.leaves_in(t0 + Duration::from_secs(60)), None, "and nothing waits to be told");
    // The same instant says the same: nothing in it is a wait.
    let mut again = brought(t0);
    again.point(Some((300.0, ALONG)));
    assert!(!again.settle(&strip(), t0), "no time at all has to pass");
}

#[test]
fn the_margin_brings_nothing_to_a_strip_that_is_down() {
    let t0 = Instant::now();
    let mut drawer = brought(t0);
    drawer.point(Some((ROW + 3.0, ALONG)));
    assert!(drawer.settle(&strip(), t0), "kept in the margin");
    drawer.point(Some((ROW + MARGIN, ALONG)));
    assert!(!drawer.settle(&strip(), t0), "gone");
    drawer.point(Some((ROW + 3.0, ALONG)));
    assert!(!drawer.settle(&strip(), t0 + ms(5)), "the pointer coming back into the margin does not bring it again");
    drawer.point(Some((ROW - 1.0, ALONG)));
    assert!(drawer.settle(&strip(), t0 + ms(10)), "the row does");
}

#[test]
fn a_press_in_the_margin_is_a_press_over_the_panes_and_one_in_the_row_is_not() {
    let t0 = Instant::now();
    let mut drawer = brought(t0);
    drawer.point(Some((20.0, ALONG)));
    drawer.press(&strip());
    assert!(drawer.is_up(), "a press in the row is the row's own");
    drawer.point(Some((ROW + 4.0, ALONG)));
    assert!(drawer.settle(&strip(), t0), "the margin keeps it");
    drawer.press(&strip());
    assert!(!drawer.is_up(), "but it is no part of the row: a press there puts it away at once");
    let held = Moment { held: true, ..strip() };
    let mut open = brought(t0);
    open.point(Some((ROW + 4.0, ALONG)));
    open.press(&held);
    assert!(open.is_up(), "with a menu of the strip open the press is the menu's to dismiss");
}

#[test]
fn a_strip_put_away_inside_its_band_stays_down_until_the_pointer_has_left_the_band_once() {
    let t0 = Instant::now();
    let mut drawer = brought(t0);
    drawer.put_away(&strip());
    assert!(!drawer.settle(&strip(), t0), "put away, with the pointer in the row");
    drawer.point(Some((10.0, ALONG + 1.0)));
    assert!(!drawer.settle(&strip(), t0 + ms(500)), "it does not spring back under the hand that sent it away");
    drawer.point(Some((ROW + 4.0, ALONG)));
    assert!(!drawer.settle(&strip(), t0 + ms(600)), "the margin is outside the band");
    drawer.point(Some((10.0, ALONG)));
    assert!(drawer.settle(&strip(), t0 + ms(700)), "back in the row after leaving it once: it comes again");
}

#[test]
fn what_holds_the_strip_keeps_it_past_the_margin_and_it_goes_in_the_moment_that_is_over() {
    let t0 = Instant::now();
    let mut drawer = brought(t0);
    drawer.point(Some((400.0, ALONG)));
    let held = Moment { held: true, ..strip() };
    assert!(drawer.settle(&held, t0 + Duration::from_secs(30)), "a menu of a tab keeps it, the pointer being far away");
    assert!(!drawer.settle(&strip(), t0 + Duration::from_secs(30)), "and the moment the menu is gone, so is the strip: there is no 400 ms to begin");
    let mut by_hand = Drawer::default();
    by_hand.bring();
    by_hand.point(Some((400.0, ALONG)));
    assert!(by_hand.settle(&strip(), t0 + Duration::from_secs(60)), "a strip that a hand asked for is not ended by the pointer, as before");
}

#[test]
fn the_list_beside_it_still_has_its_six_points_no_margin_and_400_ms() {
    let t0 = Instant::now();
    let mut drawer = Drawer::default();
    drawer.point(Some((7.0, 300.0)));
    assert!(!drawer.settle(&list(), t0), "seven points from the left edge brings nothing: the strip's row is not the list's edge");
    drawer.point(Some((2.0, 300.0)));
    assert!(drawer.settle(&list(), t0));
    drawer.point(Some((281.0, 300.0)));
    assert!(drawer.settle(&list(), t0), "a point past the drawer's width: the count begins, with no margin to keep it");
    assert!(drawer.settle(&list(), t0 + ms(399)), "and it waits");
    assert!(!drawer.settle(&list(), t0 + ms(400)), "and goes at 400 ms");
}
