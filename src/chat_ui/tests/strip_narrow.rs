//! The strip in a narrow pane (T3-1 of the third audit, the owner's call): it stands in the edge at the pane's right, and the words give way to
//! it, down to 400 points. The rules with no window: how much the words give up (`gutter`) at the widths that were looked at, 950, 870, 766,
//! 678 and 420, and that at no width from 400 up do the words reach the strip. The strip drawn is `window_tests/strip_narrow.rs`.

use super::*;
use crate::chat_ui::history_rail::*;

/// Where the words of the Thread end in a pane `width` points wide, as the rows lay them out: each row is set in by the margin at the left and by
/// the margin and the gutter at the right, and the column (at most `COLUMN` wide) is in the middle of what is left.
fn words_end(width: f32) -> f32 {
    let row = width - S4 - (S4 + gutter(width));
    S4 + (row - row.min(COLUMN)) / 2.0 + row.min(COLUMN)
}

#[test]
fn the_words_give_up_nothing_where_the_column_leaves_the_strip_its_reach_at_both_sides() {
    assert_eq!(REACH, 16.0 + 28.0 + 4.0, "the scroll bar's track, the frame and the air");
    assert_eq!(roomy_from(), 780.0 + 2.0 * REACH);
    assert_eq!(roomy_from(), 876.0);
    for width in [876.0, 950.0, 1280.0, 1800.0] {
        assert_eq!(gutter(width), 0.0, "{width} points");
    }
}

#[test]
fn the_words_give_up_what_the_edge_lacks_and_never_more_than_the_reach_less_their_margin() {
    // 870: the column's free edge is 45 of the 48, so the column slides left by 3 (half of the 6 that it gives up).
    assert_eq!(gutter(870.0), 6.0);
    // From 844 down the column is the whole row (780 + 2 x 16 = 812 is where it stops to be centred, and the 32 are what the edge lacks of 48).
    for width in [844.0, 766.0, 678.0, 420.0, 400.0] {
        assert_eq!(gutter(width), 32.0, "{width} points");
    }
    assert_eq!(gutter(860.0), 16.0, "a gutter that grows as the pane narrows, 1 point for each");
    assert_eq!(REACH - S4, 32.0);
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
fn at_every_width_from_400_up_the_words_end_short_of_the_frame_by_the_air() {
    for width in 400..1800 {
        let width = width as f32;
        let frame_left = width - TRACK - FRAME;
        assert!(words_end(width) <= frame_left - AIR + 0.001, "at {width} the words end at {} and the frame begins at {frame_left}", words_end(width));
    }
}

#[test]
fn the_pane_widths_that_were_looked_at() {
    // The words end at 865 in a pane of 950 (the column is in the middle, as it always was) and at the pane's width less 48 in the others.
    assert_eq!(words_end(950.0), 865.0);
    for width in [870.0, 766.0, 678.0, 420.0] {
        assert_eq!(words_end(width), width - REACH, "{width} points");
    }
    // And the words that are left at the narrowest pane: 400 less 16 at the left and 48 at the right.
    assert_eq!(words_end(400.0) - S4, 400.0 - S4 - REACH);
    assert_eq!(400.0 - S4 - REACH, 336.0);
}

#[test]
fn a_thread_that_has_no_strip_keeps_all_of_its_room() {
    assert_eq!(gutter_for(2, Some(678.0)), 0.0, "two messages are no strip");
    assert_eq!(gutter_for(0, Some(678.0)), 0.0);
    assert_eq!(gutter_for(12, None), 0.0, "a pane that is not measured yet is drawn whole, as the strip waits for the measure");
    assert_eq!(gutter_for(12, Some(399.9)), 0.0, "under the narrowest pane there is no strip and so no room kept for it");
    assert_eq!(gutter_for(3, Some(678.0)), 32.0, "three messages are the first that have it");
    assert_eq!(gutter_for(12, Some(950.0)), 0.0, "a wide pane needs none");
}

#[test]
fn the_gutter_is_kept_whether_or_not_the_whole_thread_is_in_view() {
    // `hidden_for` says `Fits` where all of it is on the screen and draws nothing then; the room is kept all the same, because it is a thing of
    // how the words are laid out and `Fits` is a thing of what that layout comes to: a Thread that just fits would otherwise come and go
    // between two layouts. `gutter_for` is given no `fits` at all.
    assert_eq!(hidden_for(12, Some(678.0), true), Some(Hidden::Fits));
    assert_eq!(gutter_for(12, Some(678.0)), 32.0);
    assert_eq!(hidden_for(12, Some(678.0), false), None);
}
