//! A block folds in a pane that is scrolled back (fix104 g3, b335): the pane keeps its FIRST row where it is. It used to be counted up from the
//! last row, which at the foot of the history is the live prompt and is right there, and in the history it let every row above the fold
//! jump down by the rows that the fold took out, the first row of the block among them, under the eyes of whoever was reading it.

use super::long_fold_window_tests::Pane;
use super::*;
use crate::cmdblocks::long_fold::Shown;
use gpui_kit::TestAppContext;

/// The grid line that the first row of the pane shows, as the pane is drawn now.
fn first_line(pane: &Pane, cx: &mut TestAppContext) -> i32 {
    cx.update(|cx| {
        let terminal = pane.terminal.read(cx);
        let term = terminal.term.lock();
        match terminal.screen_in(&term, terminal.shown_folds()) {
            Some(screen) => screen.lines().expect("the pane has rows").0,
            None => -(term.grid().display_offset() as i32),
        }
    })
}

fn last_row(pane: &Pane, cx: &mut TestAppContext) -> Shown {
    cx.update(|cx| {
        let terminal = pane.terminal.read(cx);
        let term = terminal.term.lock();
        match terminal.screen_in(&term, terminal.shown_folds()) {
            Some(screen) => *screen.rows.last().expect("the pane has rows"),
            None => Shown::Line(term.screen_lines() as i32 - 1 - term.grid().display_offset() as i32),
        }
    })
}

fn offset(pane: &Pane, cx: &mut TestAppContext) -> usize {
    cx.update(|cx| pane.terminal.read(cx).term.lock().grid().display_offset())
}

/// The pane is scrolled back so that its first row is `rows_above` rows over the row the command of the first block was typed on (under it, when
/// that is negative).
fn scroll_to_the_head_of_the_first_block(pane: &Pane, cx: &mut TestAppContext, rows_above: i32) {
    cx.update(|cx| {
        let terminal = pane.terminal.read(cx);
        let mut term = terminal.term.lock();
        let ticks = crate::cmdblocks::ticks(&term, term.topmost_line(), term.bottommost_line());
        let command = ticks.first().expect("the first block").command_line.0;
        let now = term.grid().display_offset() as i32;
        let wanted = rows_above - command;
        term.scroll_display(Scroll::Delta(wanted - now));
    });
}

#[gpui_kit::test]
fn a_block_that_folds_in_a_pane_that_is_scrolled_back_leaves_the_first_row_of_the_pane_where_it_is(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let mut pane = Pane::open(cx);
    // A second long output below the first, so that there is more under the fold than a pane is tall and the pane stays up in the history.
    pane.count(cx, 3_000, 9_600_001);
    pane.count(cx, 3_000, 9_600_101);
    pane.draw(cx);
    scroll_to_the_head_of_the_first_block(&pane, cx, 3);
    pane.draw(cx);
    let first = first_line(&pane, cx);
    let before = offset(&pane, cx);
    assert!(before > 5_000, "the pane is up in the history of the first block, not at its foot: {before}");

    pane.fold(cx, 9_600_001, true);
    pane.draw(cx);
    let screen = pane.drawn(cx).expect("the fold is drawn");
    assert_eq!(screen.lines().expect("rows").0, first, "the first row of the pane shows the same line of the grid as before the fold");
    assert_eq!(first_line(&pane, cx), first, "and what the pane is scrolled to says the same");
    assert!(matches!(screen.rows[0], Shown::Line(line) if line == first), "the first row is a line and not the row of the fold: {:?}", screen.rows[0]);
    let (row, hidden) = screen.more_rows().next().map(|(row, hidden)| (row, *hidden)).expect("the fold's row is in view");
    assert_eq!(hidden.count(), 2_984);
    assert!((4..=16).contains(&row), "the fold stands below the head of the block, in row {row}");
    // What was below the fold is now in view: the pane is still scrolled back, by less rows than before, and shows the tail that follows the fold.
    let after = offset(&pane, cx);
    assert!(after > 0 && after < before, "the pane is still scrolled back, by {after} lines where it was {before}");
    assert!(matches!(screen.rows[row + 1], Shown::Line(line) if line == hidden.last + 1), "the tail of the block follows its fold");

    // It goes back the same way: the first row stays where it is when the block is shown whole again.
    pane.fold(cx, 9_600_001, false);
    pane.draw(cx);
    assert!(pane.drawn(cx).is_none());
    assert_eq!(first_line(&pane, cx), first, "shown whole again, the pane begins on the line it began on");
    assert_eq!(offset(&pane, cx) as i32, -first);
}

#[gpui_kit::test]
fn when_the_first_row_of_the_pane_is_among_the_rows_a_fold_leaves_out_the_first_row_becomes_the_fold_and_unfolding_gives_back_its_first_line(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let mut pane = Pane::open(cx);
    pane.count(cx, 3_000, 9_610_001);
    pane.count(cx, 3_000, 9_610_101);
    pane.draw(cx);
    // The first row of the pane is deep in the middle of the output: the lines 1,400 or so of 3,000.
    scroll_to_the_head_of_the_first_block(&pane, cx, -1_400);
    pane.draw(cx);
    let first = first_line(&pane, cx);

    pane.fold(cx, 9_610_001, true);
    pane.draw(cx);
    let screen = pane.drawn(cx).expect("the fold is drawn");
    assert!(matches!(screen.rows[0], Shown::More(_)), "the first row is the fold's row, which stands for the line that was the first: {:?}", screen.rows[0]);
    let hidden = screen.hidden[0];
    assert!(hidden.holds(first), "the line that was the first row is one of those the fold leaves out");
    assert_eq!(screen.lines().expect("rows").0, hidden.first);

    pane.fold(cx, 9_610_001, false);
    pane.draw(cx);
    assert_eq!(first_line(&pane, cx), hidden.first, "the first row of the whole pane is the first of the lines that the fold stood for");
}

#[gpui_kit::test]
fn a_pane_at_the_foot_of_the_history_keeps_its_last_row_when_a_block_folds_as_it_always_did(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let mut pane = Pane::open(cx);
    pane.count(cx, 3_000, 9_620_001);
    pane.count(cx, 3, 9_620_101);
    pane.draw(cx);
    assert_eq!(offset(&pane, cx), 0, "the pane is at the foot");
    let last = last_row(&pane, cx);
    pane.fold(cx, 9_620_001, true);
    pane.draw(cx);
    assert_eq!(offset(&pane, cx), 0, "a pane that follows the shell goes on following it");
    assert_eq!(last_row(&pane, cx), last, "the last row, where the prompt is, is the row it was");
    pane.fold(cx, 9_620_001, false);
    pane.draw(cx);
    assert_eq!((offset(&pane, cx), last_row(&pane, cx)), (0, last));
}

#[gpui_kit::test]
fn the_only_long_block_of_a_pane_that_is_folded_and_shown_again_leaves_the_pane_at_the_line_it_began_on(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let mut pane = Pane::open(cx);
    // One long output and nothing under it but the prompt: the fold leaves less than a pane of rows, so the pane is at the foot while the block is
    // folded, and the foot does not say where it was. The way back has to (the scene `golden_long_fold`: the whole output with the pane at its first
    // row, folded, then shown whole again with the pane where it was, and not at the end of the 3,000 lines).
    pane.count(cx, 3_000, 9_630_001);
    pane.draw(cx);
    scroll_to_the_head_of_the_first_block(&pane, cx, 3);
    pane.draw(cx);
    let first = first_line(&pane, cx);
    assert!(offset(&pane, cx) > 2_500, "the pane is up at the head of the block: {}", offset(&pane, cx));

    pane.fold(cx, 9_630_001, true);
    pane.draw(cx);
    assert_eq!(offset(&pane, cx), 0, "the folded block fits the pane, so the pane is at the foot");

    pane.fold(cx, 9_630_001, false);
    pane.draw(cx);
    assert!(pane.drawn(cx).is_none());
    assert_eq!(first_line(&pane, cx), first, "shown whole again, the pane begins on the line it began on");
    assert_eq!(offset(&pane, cx) as i32, -first);

    // The way back is for one unfold: a second fold and unfold of the pane at its head do it again, and an unfold of a block that was not folded
    // from the head leaves the pane alone.
    pane.fold(cx, 9_630_001, true);
    pane.draw(cx);
    pane.fold(cx, 9_630_001, false);
    pane.draw(cx);
    assert_eq!(first_line(&pane, cx), first, "and again");
}

#[gpui_kit::test]
fn what_is_written_into_the_pane_while_its_block_is_folded_ends_the_way_back_and_the_pane_stays_at_the_foot(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let mut pane = Pane::open(cx);
    pane.count(cx, 3_000, 9_640_001);
    pane.draw(cx);
    scroll_to_the_head_of_the_first_block(&pane, cx, 3);
    pane.draw(cx);

    pane.fold(cx, 9_640_001, true);
    pane.draw(cx);
    assert_eq!(offset(&pane, cx), 0);
    // The shell goes on: the next command is what the person is looking at now, and a fold that goes must not take the pane away from it.
    pane.count(cx, 3, 9_640_101);
    pane.draw(cx);
    assert_eq!(offset(&pane, cx), 0, "the pane follows the shell");

    pane.fold(cx, 9_640_001, false);
    pane.draw(cx);
    assert_eq!(offset(&pane, cx), 0, "the pane that follows the shell goes on following it when the old block is shown whole again");
}

#[gpui_kit::test]
fn the_way_back_is_the_way_of_one_block_only(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let mut pane = Pane::open(cx);
    pane.count(cx, 3_000, 9_650_001);
    pane.draw(cx);
    scroll_to_the_head_of_the_first_block(&pane, cx, 3);
    pane.draw(cx);
    pane.fold(cx, 9_650_001, true);
    pane.draw(cx);
    assert_eq!(offset(&pane, cx), 0);
    // Another block is shown whole (it was never folded) while the first is folded: the pane is at the foot and stays there.
    pane.fold(cx, 9_650_999, false);
    pane.draw(cx);
    assert_eq!(offset(&pane, cx), 0, "a block that was not folded gives nothing back");
    pane.fold(cx, 9_650_001, false);
    pane.draw(cx);
    assert_eq!(offset(&pane, cx), 0, "and it has used up the way back that the first fold left");
}
