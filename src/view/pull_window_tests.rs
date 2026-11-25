//! The soft pull past the top of the history (`[terminal] overscroll`) as the element draws it, in a window of GPUI's test platform. The
//! arithmetic of the pull is pinned in `smooth::tests`, and the view's own number for it in `smooth_window_tests`; this reads what the
//! element STORED for the frame (`geometry.shift`), the number the rows are drawn at, and not `shift()` of the view, which is only the
//! sum of what the wheel gave and what a dragged size leaves, before the element has had its say. A pane that is not being dragged to a
//! new size draws the wheel's pull whole, which is more than a row; one that is keeps the two together under a row.
use super::resize_window_tests::FRAME;
use super::smooth::MOST_PULL;
use super::smooth_window_tests::{frames, history, points, shift, with_smooth_pane};
use super::wheel_window_tests::Pane;
use super::*;
use crate::resize_look::{ResizeLook, ResizeRewrap};
use gpui_kit::TestAppContext;

/// Only the lines that the grid moves are held where they were while the pane's size is dragged: no anchoring to the lower edge, no dissolve.
const SLIDING: ResizeLook = ResizeLook { anchors: false, slides: true, rewrap: ResizeRewrap::Off };

/// What a frame has of the shift, three ways: what the element stored, what the view says it is made of (the sum, before the element cuts
/// it) and the part of that sum that a dragged size leaves.
struct Drawn {
    stored: f32,
    summed: f32,
    glide: f32,
}

fn drawn(cx: &mut TestAppContext, pane: &Pane) -> Drawn {
    cx.update(|cx| {
        let view = pane.view.read(cx);
        Drawn { stored: view.geometry.shift, summed: view.shift(), glide: view.glide.drawn() }
    })
}

/// The window made `high` points taller (shorter when negative) a frame after the last one, and drawn: a drag of a divider.
fn drag(cx: &mut TestAppContext, pane: &Pane, high: f32) {
    cx.update_window(pane.handle, |_, window, cx| {
        let now = window.viewport_size();
        window.resize(gpui_kit::size(now.width, now.height + px(high)));
        window.bounds_changed(cx);
    })
    .expect("the window is open");
    pane.wait(cx, FRAME);
    pane.draw(cx);
}

#[gpui_kit::test]
fn a_pull_past_the_top_of_the_history_is_drawn_whole_in_a_pane_that_is_not_being_resized(cx: &mut TestAppContext) {
    with_smooth_pane(cx, 1400, true, |cx, pane| {
        let row = pane.row(cx);
        let top = history(cx, pane);
        assert!(top > 20, "the pane has a history ({top})");
        // To the top of it by whole rows (what is pushed on is a pull that springs back), and then pushed on by a trackpad: 30 events of
        // 10 points are a pull of 22 points of the 24 that it gives at most.
        points(cx, pane, top as f32 * row + 5.0 * row);
        frames(cx, pane, 400);
        assert_eq!((pane.up(cx), shift(cx, pane)), (top, 0.0), "at the top, at rest");
        for _ in 0..30 {
            points(cx, pane, 10.0);
        }
        pane.draw(cx);
        let now = drawn(cx, pane);
        eprintln!("pull_row_clamp: the row is {row:.2}, the wheel gave {:.2}, the element stored {:.2}", now.summed, now.stored);
        assert_eq!(now.glide, 0.0, "a pane that is not being dragged to a new size has nothing of a glide");
        assert!(now.summed > row && now.summed <= MOST_PULL + 1e-3, "the wheel pulled the pane by more than a row, and by less than the most: {}", now.summed);
        assert!(
            now.stored > row,
            "the element drew the pull cut at a row: it stored {:.2} of the {:.2} that the wheel gave (the row is {row:.2})",
            now.stored,
            now.summed
        );
        assert!((now.stored - now.summed).abs() < 1e-3, "and with no glide it is the wheel's own: {:.2} against {:.2}", now.stored, now.summed);
    });
}

#[gpui_kit::test]
fn a_pane_whose_size_is_being_dragged_keeps_the_wheels_shift_and_the_glide_together_under_a_row(cx: &mut TestAppContext) {
    with_smooth_pane(cx, 1450, true, |cx, pane| {
        cx.update(|cx| pane.view.update(cx, |view, cx| view.set_resize_look(SLIDING, cx)));
        // A first frame with the look on, so that the pane has been seen once at the size that it starts from.
        pane.draw(cx);
        let row = pane.row(cx);
        let rest = drawn(cx, pane);
        assert_eq!((rest.stored, rest.glide), (0.0, 0.0), "a pane at rest is on its lines");
        // The trackpad has moved the pane more than half a row, and at the next frame a row is gone from its height: the grid gives its
        // first line to the history, and the glide holds the lines where they were, which is down by most of a row.
        points(cx, pane, 0.7 * row);
        drag(cx, pane, -row);
        let now = drawn(cx, pane);
        eprintln!("pull_row_clamp: the row is {row:.2}, wheel and glide made {:.2} ({:.2} of it the glide's), the element stored {:.2}", now.summed, now.glide, now.stored);
        assert!(now.glide > 0.5 * row, "the glide holds the lines down: {:.2}", now.glide);
        assert!(now.summed > row, "the two together are more than a row: {:.2}", now.summed);
        assert!(now.stored < row, "and the element keeps them under it: it stored {:.2} (the row is {row:.2})", now.stored);
        assert!(now.stored > 0.5 * row, "without taking more of the shift than the cut: {:.2}", now.stored);
    });
}
