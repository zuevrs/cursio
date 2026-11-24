//! The strip in a narrow pane (T3-1 of the third audit, the owner's call): it stands in the edge at the pane's left, and the words give way to
//! it, down to 400 points. The rules with no window: how much the words give up (`gutter`) at the widths that were looked at, 950, 870, 766,
//! 678 and 420, and that at no width from 400 up do the words reach the strip. The strip drawn is `window_tests/strip_narrow.rs`.

use super::*;
use crate::chat_ui::history_rail::*;

/// Where the words of the Thread begin and end in a pane `width` points wide, as the rows lay them out: each row is set in by the margin and
/// the gutter at the left and by the margin alone at the right, and the column (at most `COLUMN` wide) is in the middle of what is left.
pub(super) fn words_span(width: f32) -> (f32, f32) {
    let row = width - S4 - (S4 + gutter(width));
    let col = row.min(COLUMN);
    let left = S4 + gutter(width) + (row - col) / 2.0;
    (left, left + col)
}

#[test]
fn the_words_give_up_nothing_where_the_column_leaves_the_strip_its_reach_at_both_sides() {
    assert_eq!(REACH, 8.0 + 28.0 + 4.0, "the inset, the frame and the air");
    assert_eq!(roomy_from(), 780.0 + 2.0 * REACH);
    assert_eq!(roomy_from(), 860.0);
    for width in [860.0, 950.0, 1280.0, 1800.0] {
        assert_eq!(gutter(width), 0.0, "{width} points");
    }
}

#[test]
fn the_words_give_up_what_the_edge_lacks_and_never_more_than_the_reach_less_their_margin() {
    // 850: the column's free edge is 35 of the 40, so the column slides right by 5 (half of the 10 that it gives up).
    assert_eq!(gutter(850.0), 10.0);
    // From 836 down the column is the whole row (780 + 16 + 40 = 836 is where it stops to be centred, and the 24 are what the row's own margin
    // leaves of the 40).
    for width in [836.0, 766.0, 678.0, 420.0, 400.0] {
        assert_eq!(gutter(width), 24.0, "{width} points");
    }
    assert_eq!(gutter(859.0), 1.0, "a gutter that grows as the pane narrows, 1 point for each");
    assert_eq!(gutter(844.0), 16.0);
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
    // The column is in the middle, as it always was, in a pane of 950 (it ends at 865) and in one of 870 (it ends at 825).
    assert_eq!(words_span(950.0), (85.0, 865.0));
    assert_eq!(words_span(870.0), (45.0, 825.0));
    // In the others the words are the whole row: they begin at the strip's reach and end at the margin, which is all that the right gives up.
    for width in [766.0, 678.0, 420.0] {
        assert_eq!(words_span(width), (REACH, width - S4), "{width} points");
    }
    // And the words that are left at the narrowest pane: 400 less 40 at the left and 16 at the right.
    let (left, right) = words_span(400.0);
    assert_eq!(right - left, 344.0);
    assert_eq!(400.0 - REACH - S4, 344.0);
}

// Mended to the new fact (his A1083a, b4001; rule 8): the room that the strip will need is kept from the FIRST message, one before the strip itself comes (`hidden_for` still says `Few` for
// one), so that the second message moves nothing. A message alone was "no strip, and so no room", and the whole column stepped aside at the second.
#[test]
fn the_room_for_the_strip_is_kept_from_the_first_message_and_never_where_the_strip_could_not_be() {
    assert_eq!(gutter_for(1, Some(678.0)), 24.0, "a message alone has no strip and keeps the room that the strip will need, so that the second message moves nothing");
    assert_eq!(gutter_for(0, Some(678.0)), 0.0, "a Thread with no message is one block in the middle of the pane and keeps none");
    assert_eq!(gutter_for(12, None), 0.0, "a pane that is not measured yet is drawn whole, as the strip waits for the measure");
    assert_eq!(gutter_for(12, Some(399.9)), 0.0, "under the narrowest pane there is no strip and so no room kept for it");
    assert_eq!(gutter_for(1, Some(399.9)), 0.0, "and not for one message");
    assert_eq!(gutter_for(2, Some(399.9)), 0.0, "and not for two messages either");
    assert_eq!(gutter_for(2, Some(678.0)), 24.0, "two messages have it, as the one before them did");
    assert_eq!(gutter_for(3, Some(678.0)), 24.0, "and so have the ones after them");
    assert_eq!(gutter_for(2, Some(850.0)), 10.0, "a pane that lacks a little of the room the strip wants has the little that it lacks");
    assert_eq!(gutter_for(12, Some(950.0)), 0.0, "a wide pane needs none");
    assert_eq!(gutter_for(2, Some(950.0)), 0.0, "two messages in a wide pane need none either");
    // The second message changes nothing at any width, and nor do the ones after it: the room is the same for one message as for two or twelve.
    for width in [400.0, 420.0, 678.0, 766.0, 836.0, 850.0, 859.0, 860.0, 950.0, 1280.0] {
        assert_eq!(gutter_for(1, Some(width)), gutter_for(2, Some(width)), "{width} points: the second message must not change the room");
        assert_eq!(gutter_for(2, Some(width)), gutter_for(12, Some(width)), "{width} points: nor must the ones after it");
    }
    const { assert!(ROOM_FROM < LEAST) };
}

#[test]
fn the_gutter_is_kept_whether_or_not_the_whole_thread_is_in_view() {
    // `hidden_for` says `Fits` where all of it is on the screen and draws nothing then; the room is kept all the same, because it is a thing of
    // how the words are laid out and `Fits` is a thing of what that layout comes to: a Thread that just fits would otherwise come and go
    // between two layouts. `gutter_for` is given no `fits` at all.
    assert_eq!(hidden_for(12, Some(678.0), true), Some(Hidden::Fits));
    assert_eq!(gutter_for(12, Some(678.0)), 24.0);
    assert_eq!(hidden_for(12, Some(678.0), false), None);
}
