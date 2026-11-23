//! The moves of the rows of the list (`b3341`) as functions of the clock: how much of a project's quiet rows is listed while its heading folds or unfolds, and what a second press in the
//! middle of a move does. No window; the pictures of it are in `list_motion_window_tests`.

use super::list_motion::{FOLD, FoldMove, pressed};
use super::*;
use std::path::Path;

/// The moment that is this part of the time of a move after `base`.
fn part(base: Instant, of: f32) -> Instant {
    base + FOLD.mul_f32(of)
}

#[test]
fn rows_that_a_fold_puts_away_go_from_whole_to_nothing_over_the_time_of_a_move_quick_at_first() {
    let base = widgets::now();
    let moves = pressed(&[], Path::new("/work/alpha"), false, base);
    assert_eq!(moves.len(), 1);
    let one = &moves[0];
    assert_eq!(one.share(base), 1.0, "the press has been made and no time has gone by: the rows are whole");
    let (early, late) = (one.share(part(base, 0.25)), one.share(part(base, 0.75)));
    assert!(1.0 > early && early > late && late > 0.0, "it goes down all the way: {early} then {late}");
    assert!(early < 0.75, "quick at first, not a straight line (a quarter of the time has taken more than a quarter): {early}");
    assert_eq!(one.share(part(base, 1.0)), 0.0);
    assert!(one.is_over(part(base, 1.0)));
    assert!(!one.is_over(part(base, 0.99)));
}

#[test]
fn rows_that_a_second_press_brings_back_go_from_nothing_to_whole_over_the_same_time() {
    let base = widgets::now();
    let moves = pressed(&[], Path::new("/work/alpha"), true, base);
    let one = &moves[0];
    assert_eq!(one.share(base), 0.0);
    let (early, late) = (one.share(part(base, 0.25)), one.share(part(base, 0.75)));
    assert!(0.0 < early && early < late && late < 1.0, "{early} then {late}");
    assert_eq!(one.share(part(base, 1.0)), 1.0);
    assert_eq!(one.share(part(base, 40.0)), 1.0, "after its end it stays where it came to");
}

#[test]
fn a_press_in_the_middle_of_a_move_turns_it_round_from_the_share_that_was_drawn_and_no_row_jumps() {
    let base = widgets::now();
    let root = Path::new("/work/alpha");
    let going = pressed(&[], root, false, base);
    let middle = part(base, 0.4);
    let drawn = going[0].share(middle);
    assert!(0.0 < drawn && drawn < 1.0);
    // The heading is folded now, so the press unfolds it: the rows come back, and begin where they were drawn.
    let back = pressed(&going, root, true, middle);
    assert_eq!(back.len(), 1, "one move for one heading");
    assert_eq!(back[0].share(middle), drawn, "no row jumps: the share is what the frame before drew");
    let (soon, end) = (back[0].share(part(base, 0.6)), back[0].share(part(base, 1.5)));
    assert!(drawn < soon && soon < end, "it goes up from there: {drawn} {soon} {end}");
    assert_eq!(end, 1.0, "and arrives over the whole of its time, from the press");
}

#[test]
fn the_moves_of_other_headings_go_on_and_the_ones_that_have_come_to_their_end_are_let_go() {
    let base = widgets::now();
    let (alpha, beta, gamma) = (Path::new("/work/alpha"), Path::new("/work/beta"), Path::new("/work/gamma"));
    let one = pressed(&[], alpha, false, base);
    let two = pressed(&one, beta, false, part(base, 0.5));
    let roots = |moves: &[FoldMove]| moves.iter().map(|one| one.root.clone()).collect::<Vec<_>>();
    assert_eq!(roots(&two), [alpha, beta], "a press on another heading does not end the move of the first");
    let three = pressed(&two, gamma, false, part(base, 1.25));
    assert_eq!(roots(&three), [beta, gamma], "the move of the first came to its end and is let go; the second is still on");
}
