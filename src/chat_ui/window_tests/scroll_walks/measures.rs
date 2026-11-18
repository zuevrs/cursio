//! A height is measured again only when something gives a reason to (b2502). Cursor measures a settled row again only when its state key changes (`settled-measured`), so that a row that
//! is at rest costs no measuring and cannot flutter. Here the rows that the list keeps over the one at the top are measured again by `Scroller::keep_fresh` for exactly two reasons: the
//! Thread told that the row changed (`remeasure_items`, which is the state key: a disclosure, a fold, a picture that came, a splice), and then in each frame for `SETTLE` (half a second);
//! and a hand that climbs, for the three rows that it is about to come to. At rest, with no hand and nothing changed, no row is measured again, ever. These walks count the times and pin it.

use super::*;
use crate::chat_ui::scroller::kept_fresh;

/// How many times `keep_fresh` had rows measured again in each of `frames` frames.
fn per_frame(opened: &Opened, cx: &mut TestAppContext, frames: usize) -> Vec<usize> {
    (0..frames)
        .map(|_| {
            let before = kept_fresh();
            opened.frame(cx);
            kept_fresh() - before
        })
        .collect()
}

#[gpui_kit::test]
fn the_rows_over_the_view_are_measured_again_in_each_frame_of_the_half_second_after_their_state_changed_and_never_after_it(cx: &mut TestAppContext) {
    let opened = open_the_thread(cx, BIG, Vec::new());
    let (at, under) = target_of(&opened, cx, Change::Command);
    stand_at(&opened, cx, under);
    opened.settle(cx, 600);
    let idle = per_frame(&opened, cx, 40);
    assert!(idle.iter().all(|times| *times == 0), "nothing changed and no hand moves: no row is measured again in 40 frames: {idle:?}");
    for (turn, name) in ["opens", "shuts again"].iter().enumerate() {
        change_it(&opened, cx, Change::Command, at);
        let after = per_frame(&opened, cx, 80);
        eprintln!("measures\tthe card {name}\t{after:?}");
        assert!(after[..25].iter().all(|times| *times > 0), "the card {name} (change {}): its row is measured again in each of the frames of the half second after it: {after:?}", turn + 1);
        assert!(after[40..].iter().all(|times| *times == 0), "the card {name} (change {}): its state is settled, and no row is measured again after the half second: {after:?}", turn + 1);
    }
}

#[gpui_kit::test]
fn a_hand_that_climbs_has_the_rows_it_comes_to_measured_again_only_while_it_climbs(cx: &mut TestAppContext) {
    let opened = open_the_thread(cx, BIG, Vec::new());
    let (_, under) = target_of(&opened, cx, Change::Command);
    stand_at(&opened, cx, under + 6);
    opened.settle(cx, 600);
    let mut climbing = Vec::new();
    for _ in 0..40 {
        send(&opened, cx, pad(PAD));
        let before = kept_fresh();
        opened.frame(cx);
        climbing.push(kept_fresh() - before);
    }
    let after = per_frame(&opened, cx, 80);
    eprintln!("measures\ta hand climbs: while it does {climbing:?}, and after it {after:?}");
    assert!(climbing.iter().sum::<usize>() > 0, "the rows that the hand is about to come to are measured again while it climbs: {climbing:?}");
    assert!(after[40..].iter().all(|times| *times == 0), "the hand stopped and nothing changed: no row is measured again: {after:?}");
}
