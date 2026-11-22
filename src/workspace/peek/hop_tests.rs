//! `n` and `p` in the body of a change that Cursio draws itself (the kit's viewer has its own, `kit::hop`): the view goes to the start of the next piece
//! and of the one before it, the way the head's `[` and `]` go from file to file. The places are read off the scroll (the blocks of the body are the pieces
//! one for one and a last block after them), so the pure parts are pinned on numbers and the whole of it in a window of GPUI's test platform: a folder of the
//! test's own with real git, the change over the panes, the keys pressed through the window's own dispatch.

use super::more_tests::{Scene, frame, offset_of, open, press, project, scene};
use super::*;
use gpui_kit::TestAppContext;

#[test]
fn n_goes_to_the_next_piece_and_the_last_stays_the_last() {
    assert_eq!(piece_hop(0, false, 3, true), Some(1));
    assert_eq!(piece_hop(0, true, 3, true), Some(1), "from inside the first piece too");
    assert_eq!(piece_hop(1, false, 3, true), Some(2));
    assert_eq!(piece_hop(2, false, 3, true), None, "the last piece has no next one");
    assert_eq!(piece_hop(3, false, 3, true), None, "under the last piece, in what follows it");
    assert_eq!(piece_hop(0, false, 0, true), None, "a change with no piece");
}

#[test]
fn p_goes_to_the_start_of_the_piece_that_is_read_and_from_its_start_to_the_one_before() {
    assert_eq!(piece_hop(2, true, 3, false), Some(2), "gone into the last piece: its start");
    assert_eq!(piece_hop(2, false, 3, false), Some(1), "at its start: the one before");
    assert_eq!(piece_hop(1, true, 3, false), Some(1));
    assert_eq!(piece_hop(0, true, 3, false), Some(0), "into the first piece: the top");
    assert_eq!(piece_hop(0, false, 3, false), None, "at the top there is nothing before");
    assert_eq!(piece_hop(3, true, 3, false), Some(2), "under the last piece: the last piece");
    assert_eq!(piece_hop(3, false, 3, false), Some(2));
    assert_eq!(piece_hop(0, true, 0, false), None, "a change with no piece");
}

#[test]
fn the_block_at_the_top_is_the_last_that_began_and_a_hair_before_a_start_is_the_start() {
    let tops = [0.0, 100.0, 250.0, 400.0];
    assert_eq!(block_at(&tops, 0.0), (0, false));
    assert_eq!(block_at(&tops, 40.0), (0, true));
    assert_eq!(block_at(&tops, 100.0), (1, false), "exactly at a start");
    assert_eq!(block_at(&tops, 99.6), (1, false), "a hair before it, as the arithmetic of a scroll leaves it");
    assert_eq!(block_at(&tops, 101.5), (1, true));
    assert_eq!(block_at(&tops, 5000.0), (3, true));
    assert_eq!(block_at(&[], 10.0), (0, false), "nothing is drawn yet");
}

/// The offset of the scroll that puts the block `ix` of the body at the top of the view: what a hop to it leaves.
fn offset_for(cx: &mut TestAppContext, scene: &Scene, ix: usize) -> f32 {
    cx.update(|cx| {
        let peek = scene.workspace.read(cx).files.card.peek.as_ref().expect("a change is looked at");
        let block = peek.scroll.bounds_for_item(ix).expect("the block is drawn");
        f32::from(peek.scroll.bounds().top() - block.top())
    })
}

/// The view is at the start of block `ix` (to a point).
fn at_start_of(cx: &mut TestAppContext, scene: &Scene, ix: usize) {
    let (now, want) = (offset_of(cx, scene), offset_for(cx, scene, ix));
    assert!((now - want).abs() < 1.0, "block {ix} is at the top: the offset is {now} and should be {want}");
}

#[gpui_kit::test]
fn n_and_p_hop_from_piece_to_piece_and_p_from_inside_a_piece_goes_to_its_start(cx: &mut TestAppContext) {
    // Twenty pieces, a hundred lines apart: far more than a window shows.
    let at: Vec<usize> = (50..2000).step_by(100).collect();
    let project = project("hop", 2000, &at);
    let scene = scene(cx, project.path(), false);
    open(cx, &scene, "f.txt", files::Mark::Modified, Some(gitops::Scope::Unstaged));
    assert_eq!(offset_of(cx, &scene), 0.0, "a change is read from its top");
    press(cx, &scene, "n");
    at_start_of(cx, &scene, 1);
    press(cx, &scene, "n");
    at_start_of(cx, &scene, 2);
    press(cx, &scene, "p");
    at_start_of(cx, &scene, 1);
    // A little way into the piece: p is its start, and from its start the one before it.
    let inside = offset_for(cx, &scene, 1) - 40.0;
    cx.update(|cx| {
        let peek = scene.workspace.read(cx).files.card.peek.as_ref().expect("a change is looked at");
        peek.scroll.set_offset(gpui_kit::point(gpui_kit::px(0.0), gpui_kit::px(inside)));
    });
    frame(cx, &scene);
    press(cx, &scene, "p");
    at_start_of(cx, &scene, 1);
    press(cx, &scene, "p");
    at_start_of(cx, &scene, 0);
    press(cx, &scene, "p");
    at_start_of(cx, &scene, 0);
}

#[gpui_kit::test]
fn n_stays_where_it_is_after_the_last_piece_and_p_goes_back_up_from_there(cx: &mut TestAppContext) {
    let at: Vec<usize> = (50..2000).step_by(100).collect();
    let project = project("hop_end", 2000, &at);
    let scene = scene(cx, project.path(), false);
    open(cx, &scene, "f.txt", files::Mark::Modified, Some(gitops::Scope::Unstaged));
    // More presses than pieces: the view comes to rest at the end of the change, where the last pieces are all within one screen and no piece can
    // be brought to the top. There `n` has nowhere to go, and `p` goes back to the start of the piece that is read.
    for _ in 0..24 {
        press(cx, &scene, "n");
    }
    let end = offset_of(cx, &scene);
    assert!(end < -1000.0, "the view went a long way down: {end}");
    press(cx, &scene, "n");
    assert_eq!(offset_of(cx, &scene), end, "the last stays the last");
    press(cx, &scene, "p");
    assert!(offset_of(cx, &scene) > end, "p went back up from the end: {end} then {}", offset_of(cx, &scene));
}
