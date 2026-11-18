//! The control of the swipe walks over runs that were opened a moment before the reader came (`g_swipe_*_a_moment_ago`, b2475). Those walks are pinned at no jump, and a walk that
//! is green says nothing unless the same walk is seen to jump where the fault is. The fault was a disclosure that played its change in a row that the list lays out for its overdraw
//! only (`motion::out_of_sight`); here every such row plays it again, in this thread, and the swipes that stood at 3 and 2 frames of 50 beyond the hand are seen to jump.

use super::*;
use crate::chat_ui::motion;

#[gpui_kit::test]
fn rows_that_play_their_moves_out_of_sight_are_seen_to_jump_by_the_swipe_of_sixty_four_points(cx: &mut TestAppContext) {
    motion::play_when_out_of_sight(true);
    let swipe = swipe_up(cx, "x_swipe_64_plays_out_of_sight", 64.0, 400);
    motion::play_when_out_of_sight(false);
    assert!(swipe.jumps > 0, "with the moves played out of sight the swipe over runs opened a moment ago jumps, and the walk sees it: {} frames of {}", swipe.jumps, swipe.frames);
    assert!(swipe.worst > 1.5, "and by the height that a move had not yet given when the row was measured: {:+.1}", swipe.worst);
}

#[gpui_kit::test]
fn rows_that_play_their_moves_out_of_sight_are_seen_to_jump_by_the_swipe_of_a_hundred_and_ninety_two_points(cx: &mut TestAppContext) {
    motion::play_when_out_of_sight(true);
    let swipe = swipe_up(cx, "x_swipe_192_plays_out_of_sight", 192.0, 400);
    motion::play_when_out_of_sight(false);
    assert!(swipe.jumps > 0, "with the moves played out of sight the swipe over runs opened a moment ago jumps, and the walk sees it: {} frames of {}", swipe.jumps, swipe.frames);
    assert!(swipe.worst > 1.5, "and by the height that a move had not yet given when the row was measured: {:+.1}", swipe.worst);
}
