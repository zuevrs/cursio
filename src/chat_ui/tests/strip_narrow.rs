//! The strip in a narrow pane (T3-1 of the third audit, the owner's call): it stands in the edge at the pane's left, and the words give way to
//! it, down to 400 points. The rules with no window: how much the words give up (`gutter`) at the widths that were looked at, 950, 870, 766,
//! 678 and 420, and that at no width from 400 up do the words reach the strip. The strip drawn is `window_tests/strip_narrow.rs`.

use super::*;
use crate::chat_ui::history_rail::*;

/// Where the words of the Thread begin and end in a pane `width` points wide, as the rows lay them out: each row is set in by the margin and
/// the gutter at the left, and the column (at most `COLUMN` wide) is in the middle of what is left.
fn words_span(width: f32) -> (f32, f32) {
    let gutter = gutter(width);
    let row = width - S4 - S4 - gutter;
    let col = row.min(COLUMN);
    let left = S4 + gutter + (row - col) / 2.0;
    (left, left + col)
}

#[test]
fn the_words_give_up_nothing_where_the_column_leaves_the_strip_its_reach_at_both_sides() {
    assert_eq!(TRACK, 16.0, "the scroll bar's track stays at the pane's right edge");
    assert_eq!(REACH, INSET + FRAME + AIR);
    assert_eq!(REACH, 40.0);
    assert_eq!(roomy_from(), 780.0 + 2.0 * REACH);
    assert_eq!(roomy_from(), 860.0);
    for width in [860.0, 950.0, 1280.0, 1800.0] {
        assert_eq!(gutter(width), 0.0, "{width} points");
    }
}

#[test]
fn the_words_give_up_what_the_edge_lacks_and_never_more_than_the_reach_less_their_margin() {
    assert_eq!(gutter(859.0), 1.0);
    assert_eq!(gutter(844.0), 16.0);
    for width in [836.0, 766.0, 678.0, 420.0, 400.0] {
        assert_eq!(gutter(width), 24.0, "{width} points");
    }
    assert_eq!(REACH - S4, 24.0);
}

#[test]
fn the_gutter_never_grows_as_the_pane_gets_wider() {
    let mut last = f32::MAX;
    for width in 300..1100 {
        let now = gutter(width as f32);
        assert!(now <= last, "at {width}: {now} after {last}");
        last = now;
    }
}

#[test]
fn at_every_width_from_400_up_the_words_begin_short_of_the_frame_by_the_air() {
    let frame_right = INSET + FRAME;
    for width in 400..1800 {
        let width = width as f32;
        let (left, _) = words_span(width);
        assert!(left >= frame_right + AIR - 0.001, "at {width} the words begin at {left} and the frame ends at {frame_right}");
    }
}

#[test]
fn the_pane_widths_that_were_looked_at() {
    let (_, end950) = words_span(950.0);
    assert_eq!(end950, 865.0);
    for width in [766.0, 678.0, 420.0, 400.0] {
        let (left, right) = words_span(width);
        assert!((right - (width - S4)).abs() <= 0.001, "{width} points: {left}..{right}");
    }
    let (left400, right400) = words_span(400.0);
    assert!((right400 - left400 - 344.0).abs() <= 0.001, "344 points of words at 400: {left400}..{right400}");
}

#[test]
fn a_thread_that_has_no_strip_keeps_all_of_its_room() {
    assert_eq!(gutter_for(2, Some(678.0)), 0.0, "two messages are no strip");
    assert_eq!(gutter_for(0, Some(678.0)), 0.0);
    assert_eq!(gutter_for(12, None), 0.0, "a pane that is not measured yet is drawn whole, as the strip waits for the measure");
    assert_eq!(gutter_for(12, Some(399.9)), 0.0, "under the narrowest pane there is no strip and so no room kept for it");
    assert_eq!(gutter_for(3, Some(678.0)), 24.0, "three messages are the first that have it");
    assert_eq!(gutter_for(12, Some(950.0)), 0.0, "a wide pane needs none");
}

#[test]
fn the_gutter_is_kept_whether_or_not_the_whole_thread_is_in_view() {
    assert_eq!(hidden_for(12, Some(678.0), true), Some(Hidden::Fits));
    assert_eq!(gutter_for(12, Some(678.0)), 24.0);
    assert_eq!(hidden_for(12, Some(678.0), false), None);
}
