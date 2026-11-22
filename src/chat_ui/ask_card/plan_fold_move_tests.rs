//! The fold of a plan that is long (`show all` / `show less`, b3411) moves. It was a jump: the cut words were all of them in the next frame. It is the one move of
//! the table that opens things (`Tempo::OPEN`), the way a card of a call opens, and it asks `widgets::moves()` first: where motion is not wanted the fold is at its end
//! at once. The rule is numbers and instants, so it is told here as the card of a call is in `motion.rs`: the height of the words between the cut and the whole of them.

use crate::chat_ui::motion::{Disclosures, Moving};
use crate::chat_ui::rows::{fold_way, reach};
use crate::widgets::Tempo;
use std::time::{Duration, Instant};

const KEY: &str = "ask-plan-7";
const CUT: f32 = 168.0;
const WHOLE: f32 = 612.0;

fn at(start: Instant, millis: u64) -> Instant {
    start + Duration::from_millis(millis)
}

/// How tall the words are `done` of the way through the move: the road from the cut to the whole of them (`rows::reach`), as far on as the move says (`rows::fold_way`).
fn moved_height(cut: f32, whole: f32, moving: Option<Moving>, open: bool, done: f32) -> f32 {
    reach(Some(cut), whole, fold_way(moving, open, done))
}

/// What the card does as `show all` (`open`) or `show less` is pressed after a quiet minute, at `wanted` or not: the move that the next look says, and its height `done` of the way on.
fn pressed(open: bool, wanted: bool, done: f32) -> (bool, f32) {
    let start = Instant::now();
    let mut all = Disclosures::default();
    all.look(KEY, !open, Tempo::OPEN, start, wanted);
    all.touched(KEY, at(start, 60_000));
    let moving = all.look(KEY, open, Tempo::OPEN, at(start, 60_001), wanted);
    (moving.is_some(), moved_height(CUT, WHOLE, moving, open, done))
}

#[test]
fn the_fold_of_a_plan_moves_between_the_cut_and_the_whole_and_is_at_its_end_at_once_where_motion_is_not_wanted() {
    // `show all`: from the cut, through the middle of the way, to the whole of the words.
    let (moves, start) = pressed(true, true, 0.0);
    assert!(moves, "a press on `show all` is a move");
    assert_eq!(start, CUT, "it begins at the cut");
    let (_, half) = pressed(true, true, 0.5);
    assert!(half > CUT && half < WHOLE, "half of the way is between the ends: {half}");
    let (_, end) = pressed(true, true, 1.0);
    assert_eq!(end, WHOLE, "it ends at the whole of the words");
    // `show less` goes the same way back.
    let (moves, start) = pressed(false, true, 0.0);
    assert!(moves, "a press on `show less` is a move");
    assert_eq!(start, WHOLE, "it begins at the whole of the words");
    let (_, half) = pressed(false, true, 0.5);
    assert!(half > CUT && half < WHOLE, "half of the way back is between the ends: {half}");
    let (_, end) = pressed(false, true, 1.0);
    assert_eq!(end, CUT, "it ends at the cut");
    // Where motion is not wanted there is no move, and the words are at their end from the first frame, whatever way on `done` says.
    for done in [0.0, 0.5, 1.0] {
        assert_eq!(pressed(true, false, done), (false, WHOLE), "`show all` with no motion, {done}");
        assert_eq!(pressed(false, false, done), (false, CUT), "`show less` with no motion, {done}");
    }
    // A plan that is no longer than the cut has no way to go: the height never goes under the cut.
    assert_eq!(moved_height(CUT, CUT - 40.0, None, true, 1.0), CUT);
}
