//! Where the strip of a share stands among the displays when they change (`screen_strip.rs`): in sight whatever a display did (unplugged, made smaller, a question opened under the bar), moved only by
//! what is missing, left alone while it is in sight and while only the share has news; and which display a thing that an agent points at is on. Pure: synthetic frames in the system's own coordinates
//! (up from the bottom of the main display), no window, and no size of a look is pinned, only what has to hold whatever the sizes are.

use crate::chat_ui::screen_strip::{display_of, first_frame, in_sight, review_rect, strip_frame, strip_height};
use crate::screen::attended_ui as share;
use crate::summon::Frame;

fn at(x: f64, y: f64, w: f64, h: f64) -> Frame {
    Frame { x, y, w, h }
}

/// The free parts of two displays side by side: the one with the menu bar first, and a taller one to its right.
fn desk() -> [Frame; 2] {
    [at(0.0, 0.0, 1440.0, 876.0), at(1440.0, 0.0, 1920.0, 1056.0)]
}

fn inside(frame: &Frame, free: &Frame) -> bool {
    frame.x >= free.x && frame.x + frame.w <= free.x + free.w && frame.y >= free.y && frame.y + frame.h <= free.y + free.h
}

#[test]
fn a_strip_that_is_wholly_on_a_display_is_left_where_it_is_whatever_else_changed() {
    let [main, right] = desk();
    // On one display, on the other with a question under it, and across the line where the two meet (each part of it is on a display).
    for put in [at(321.0, 700.0, 440.0, 44.0), at(1800.0, 100.0, 440.0, 200.0), at(1300.0, 400.0, 440.0, 44.0)] {
        for frees in [[main, right], [right, main]] {
            assert_eq!(in_sight(&put, &frees), put, "{put:?} among {frees:?}");
        }
    }
}

#[test]
fn a_strip_whose_display_was_unplugged_comes_to_the_edge_of_the_nearest_one_that_is_left_and_is_not_sent_back() {
    let [main, right] = desk();
    // It was on the right display, at a height that the main one also has: it is brought across, at that height, to the edge that faces where it was.
    let on_right = at(2400.0, 500.0, 440.0, 44.0);
    let seen = in_sight(&on_right, &[main]);
    assert!(inside(&seen, &main), "{seen:?}");
    assert_eq!((seen.y, seen.w, seen.h), (on_right.y, on_right.w, on_right.h), "only across: {seen:?}");
    assert_eq!(seen.x + seen.w, main.x + main.w, "to the edge that faces where it was: {seen:?}");
    // The display is plugged in again: the strip stays where it is and is not sent back, for nothing says where the person would have it.
    assert_eq!(in_sight(&seen, &[main, right]), seen);
    // A display above the main one: it is brought down to the top edge of what is left.
    let on_above = at(300.0, 1500.0, 440.0, 44.0);
    let seen = in_sight(&on_above, &[main]);
    assert!(inside(&seen, &main), "{seen:?}");
    assert_eq!((seen.x, seen.y + seen.h), (on_above.x, main.y + main.h), "only down, to the top edge: {seen:?}");
    // The one with a question under it comes whole as well: its answers are as much in sight as its Stop.
    let asking = in_sight(&at(2400.0, 500.0, 440.0, strip_height(true)), &[main]);
    assert!(inside(&asking, &main), "{asking:?}");
}

#[test]
fn a_display_that_is_made_smaller_keeps_the_strip_on_it_and_moves_it_by_what_is_missing() {
    let [main, _] = desk();
    // The display to the right is made 1280 by 720 points (what its picture is scaled to), its top where the main one's is.
    let smaller = at(1440.0, 156.0, 1280.0, 720.0);
    let cases = [
        // beyond the new right edge
        (at(2800.0, 400.0, 440.0, 44.0), at(2280.0, 400.0, 440.0, 44.0)),
        // cut by the new right edge
        (at(2500.0, 400.0, 440.0, 44.0), at(2280.0, 400.0, 440.0, 44.0)),
        // under the new bottom edge
        (at(2000.0, 100.0, 440.0, 44.0), at(2000.0, 156.0, 440.0, 44.0)),
        // both, with a question under it
        (at(2800.0, 100.0, 440.0, 200.0), at(2280.0, 156.0, 440.0, 200.0)),
    ];
    for (put, wanted) in cases {
        assert_eq!(in_sight(&put, &[main, smaller]), wanted, "{put:?} stays on the display it was on");
    }
}

#[test]
fn a_main_display_that_is_made_smaller_brings_down_a_strip_that_stood_under_its_top() {
    let was = at(0.0, 0.0, 1440.0, 876.0);
    let put = first_frame(&was, strip_height(false));
    let now = at(0.0, 0.0, 1280.0, 696.0);
    assert!(!inside(&put, &now), "it stood above what is left of the display: {put:?}");
    let seen = in_sight(&put, &[now]);
    assert!(inside(&seen, &now), "{seen:?}");
    assert_eq!((seen.x, seen.w, seen.h), (put.x, put.w, put.h), "only down: {seen:?}");
    assert_eq!(seen.y + seen.h, now.y + now.h, "to the new top: {seen:?}");
}

#[test]
fn a_strip_is_brought_in_from_any_side_by_what_is_missing_and_what_was_brought_in_stays() {
    let free = at(100.0, 50.0, 1000.0, 700.0);
    for (w, h) in [(440.0, strip_height(false)), (440.0, strip_height(true))] {
        for x in [-900.0, -300.0, -10.0, 0.0, 100.0, 400.0, 660.0, 1000.0, 1200.0, 3000.0] {
            for y in [-900.0, -300.0, 20.0, 50.0, 300.0, 506.0, 750.0, 1500.0] {
                let put = at(x, y, w, h);
                let seen = in_sight(&put, &[free]);
                assert!(inside(&seen, &free), "{put:?} -> {seen:?}");
                assert_eq!((seen.w, seen.h), (w, h), "{put:?} -> {seen:?}");
                if inside(&put, &free) {
                    assert_eq!(seen, put, "left where it is");
                } else {
                    assert_eq!(seen.x, x.clamp(free.x, free.x + free.w - w), "{put:?} -> {seen:?}");
                    assert_eq!(seen.y, y.clamp(free.y, free.y + free.h - h), "{put:?} -> {seen:?}");
                }
                assert_eq!(in_sight(&seen, &[free]), seen, "what was brought in stays: {seen:?}");
            }
        }
    }
}

#[test]
fn a_display_narrower_than_the_strip_gets_a_strip_as_wide_and_one_lower_than_the_display_keeps_its_bar_in_sight() {
    let small = at(0.0, 0.0, 300.0, 150.0);
    let narrow = in_sight(&at(100.0, 60.0, 440.0, strip_height(false)), &[small]);
    assert!(inside(&narrow, &small), "{narrow:?}");
    assert_eq!((narrow.x, narrow.w), (small.x, small.w), "as wide as the display: {narrow:?}");
    // Taller than the display (a question, on a small one): the bar is at the top of the strip and stays at the top of the display, and what does not fit is cut off at the bottom.
    let tall = in_sight(&at(100.0, -80.0, 440.0, 200.0), &[small]);
    assert_eq!(tall.y + tall.h, small.y + small.h, "its top, where the bar is, is the top of the display: {tall:?}");
}

#[test]
fn where_no_display_is_known_or_a_number_is_not_one_the_strip_is_left_alone() {
    let [main, _] = desk();
    let put = at(2000.0, 50.0, 440.0, 44.0);
    assert_eq!(in_sight(&put, &[]), put, "no display is known: there is nothing to keep it in");
    for broken in [at(f64::NAN, 0.0, 1440.0, 876.0), at(0.0, 0.0, 0.0, 0.0), at(0.0, 0.0, f64::INFINITY, 876.0)] {
        assert_eq!(in_sight(&put, &[broken]), put, "a display that is not one is no display: {broken:?}");
        assert_eq!(in_sight(&put, &[broken, main]), in_sight(&put, &[main]), "and it takes no place of one that is: {broken:?}");
    }
    let nowhere = at(f64::NAN, 50.0, 440.0, 44.0);
    let seen = in_sight(&nowhere, &[main]);
    assert!(seen.x.is_nan() && (seen.y, seen.w, seen.h) == (50.0, 440.0, 44.0), "a strip that is not a place is left alone: {seen:?}");
    assert_eq!(strip_frame(&nowhere, false, true, &[main]), None, "and nothing is put to a window that has no place");
}

#[test]
fn the_strip_is_put_only_when_it_has_to_grow_or_the_displays_changed_and_its_top_edge_stays() {
    let [main, right] = desk();
    let frees = [main, right];
    let bar = at(321.0, 700.0, 440.0, strip_height(false));
    assert_eq!(strip_frame(&bar, false, false, &frees), None, "in sight and as high as it is to be: nothing to do");
    assert_eq!(strip_frame(&bar, false, true, &frees), None, "the displays changed and it is still in sight: it stays");
    let almost = at(321.0, 700.4, 440.0, strip_height(false) + 0.3);
    assert_eq!(strip_frame(&almost, false, true, &frees), None, "a difference of less than half a point is none");
    // A question grows it downwards from its top edge, and where there is room that is all.
    let asked = strip_frame(&bar, true, false, &frees).expect("it grows");
    assert_eq!((asked.x, asked.w, asked.h), (bar.x, bar.w, strip_height(true)));
    assert_eq!(asked.y + asked.h, bar.y + bar.h, "its top edge is where it was: {asked:?}");
    // Put low, the question grows it below the display: it is lifted by what is missing.
    let low = at(321.0, 10.0, 440.0, strip_height(false));
    let lifted = strip_frame(&low, true, false, &frees).expect("it grows and is lifted");
    assert_eq!(lifted, at(321.0, 0.0, 440.0, strip_height(true)));
    // Where the person has put it, out of sight, it is left while only the share has news (a drag is not fought) and is brought back when the displays changed.
    let gone = at(5000.0, 300.0, 440.0, strip_height(false));
    assert_eq!(strip_frame(&gone, false, false, &frees), None, "no news of the displays: it is not touched");
    let back = strip_frame(&gone, false, true, &frees).expect("the displays changed: it is brought back");
    assert!(inside(&back, &right), "to the nearest display: {back:?}");
    // And where a question is waiting, the answers come with it.
    let both = strip_frame(&gone, true, true, &frees).expect("grown and brought back");
    assert!(inside(&both, &right) && (both.h - strip_height(true)).abs() < 1e-9, "{both:?}");
}

#[test]
fn a_thing_that_hangs_off_a_display_is_on_the_one_that_holds_most_of_it_and_one_that_is_on_none_is_on_none() {
    // A gap of sixty points between the two displays, as a desk where one is set a little apart.
    let (main, right) = (at(0.0, 0.0, 1440.0, 900.0), at(1500.0, 0.0, 1920.0, 1080.0));
    let wholes = [main, right];
    let ceiling = 900.0;
    // Its middle is on no display (it hangs off the left edge of the main one) and the main one holds what is on a display at all.
    assert_eq!(display_of(&share::Rect::new(-60.0, 100.0, 100.0, 40.0), &wholes, ceiling), Some(0));
    // Below the bottom of the displays.
    assert_eq!(display_of(&share::Rect::new(200.0, 890.0, 40.0, 40.0), &wholes, ceiling), Some(0));
    // Its middle is in the gap: the display with more of it, on either side.
    assert_eq!(display_of(&share::Rect::new(1400.0, 100.0, 160.0, 40.0), &wholes, ceiling), Some(1), "forty points on the main one, sixty on the other");
    assert_eq!(display_of(&share::Rect::new(1380.0, 100.0, 160.0, 40.0), &wholes, ceiling), Some(0), "sixty points on the main one, forty on the other");
    // Its middle is on a display: that one.
    assert_eq!(display_of(&share::Rect::new(1500.0, 100.0, 40.0, 40.0), &wholes, ceiling), Some(1));
    // A display that was unplugged leaves what was on it on none.
    assert_eq!(display_of(&share::Rect::new(1600.0, 100.0, 120.0, 30.0), &[main], ceiling), None);
    assert_eq!(display_of(&share::Rect::new(1600.0, 100.0, 120.0, 30.0), &[], ceiling), None);
}

#[test]
fn review_tracks_the_current_panel_across_displays_and_withdrawal() {
    let [main, other] = desk();
    let ceiling = main.y + main.h;
    let bar = first_frame(&main, strip_height(false));
    let moved = first_frame(&other, strip_height(true));
    let read = |frame| review_rect(frame, true, Some(ceiling));
    assert_eq!(read(Some(bar)), None);
    assert_eq!(read(None), None);
    assert_eq!(read(Some(Frame { x: f64::NAN, ..moved })), None);
    assert_eq!(review_rect(Some(moved), true, None), None);
    assert_eq!(review_rect(Some(moved), false, Some(ceiling)), None);
    for area in [other, main, other] {
        let panel = first_frame(&area, strip_height(true));
        let (left, top, width, height) = read(Some(panel)).unwrap();
        assert_eq!((left, width, height), (panel.x, panel.w, panel.h));
        assert_eq!(top + height, ceiling - panel.y);
    }
}
