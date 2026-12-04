//! What a frame with a fold standing costs in reads of the rows for the blocks (fix104 g3, b335). The pane's rows, the strip's ticks and the row
//! that says how many lines are left out each asked the terminal for its blocks, which is a read of every row of the history: three in a frame,
//! with the grid the same for all three. The blocks are found once for each state of the grid now (`cmdblocks::Found`), and a frame at rest
//! finds none.

use super::long_fold_window_tests::Pane;
use super::*;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::TestAppContext;

/// How many times the rows were read for their blocks while one frame was drawn.
fn scans_in_a_frame(pane: &Pane, cx: &mut TestAppContext) -> usize {
    let before = crate::testkit::cmdblocks::scans();
    cx.update_window(pane.handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
    crate::testkit::cmdblocks::scans() - before
}

#[gpui_kit::test]
fn a_frame_with_a_fold_standing_reads_the_rows_for_blocks_once_after_new_output_and_not_at_all_at_rest(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let mut pane = Pane::open(cx);
    pane.count(cx, 3_000, 9_500_001);
    pane.fold(cx, 9_500_001, true);
    pane.draw(cx);
    assert!(pane.drawn(cx).is_some(), "the fold stands, so the frame has the three that ask");

    // The shell printed one more line: the grid is not the one that the last frame read.
    pane.feed(cx, "echo hello\r\n");
    let after_output = scans_in_a_frame(&pane, cx);
    assert_eq!(after_output, 1, "one read of the rows for the three asks of the frame (it was three, one for each)");
    assert!(pane.drawn(cx).is_some(), "the fold is still drawn");

    // Nothing printed since: the blocks of the last frame are the blocks of this one.
    let at_rest = scans_in_a_frame(&pane, cx);
    assert_eq!(at_rest, 0, "a frame at rest reads no row for the blocks");
    assert_eq!(scans_in_a_frame(&pane, cx), 0);
}
