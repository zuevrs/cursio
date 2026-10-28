//! A trackpad's fling and the momentum that the system adds to it (`[terminal] smooth_scroll`, `overscroll`): the system sends events that
//! shrink until they stop (macOS gives GPUI no phase for them, they come as plain moves, and their end is silence), so the pane follows
//! each event by the point, and when the silence comes it settles on the nearest row within 150 ms and never by a jump.
use super::smooth_window_tests::{frames, history, points, shift, with_smooth_pane};
use super::wheel_window_tests::Pane;
use gpui_kit::TestAppContext;

/// How far the content is from the live screen, in points: the whole rows and the shift.
fn at(cx: &mut TestAppContext, pane: &Pane, row: f32) -> f32 {
    pane.up(cx) as f32 * row + shift(cx, pane)
}

/// What a fling sends: the hand's own events and then the system's, one for a frame, the speed dying away by a tenth at each until it is
/// under half a point.
fn fling(first: f32) -> Vec<f32> {
    let mut events = vec![first * 0.6, first * 0.8, first, first * 0.95];
    let mut speed = first * 0.9;
    while speed.abs() > 0.4 {
        events.push(speed);
        speed *= 0.9;
    }
    events
}

#[gpui_kit::test]
fn the_momentum_of_a_fling_moves_the_pane_by_every_event_and_it_ends_on_a_row(cx: &mut TestAppContext) {
    with_smooth_pane(cx, 1200, false, |cx, pane| {
        let row = pane.row(cx);
        let start = at(cx, pane, row);
        let mut sent = 0.0f32;
        let mut was = start;
        for dy in fling(60.0) {
            points(cx, pane, dy);
            sent += dy;
            // An event is the move: the content went by what it carried, and no frame between two events added or took anything.
            let now = at(cx, pane, row);
            assert!((now - was - dy).abs() < 0.01, "an event of {dy} points moved the content by {}", now - was);
            frames(cx, pane, 17);
            let after = at(cx, pane, row);
            assert!((after - now).abs() < 0.01, "a frame between two events moved the content by {}", after - now);
            was = after;
        }
        assert!(sent > 400.0, "the fling went a good way: {sent}");
        // The system's momentum is over, and its end is silence: the pane goes on to the nearest row in the 150 ms that follow, in steps
        // that are never a jump, and is then at rest.
        let mut before = at(cx, pane, row);
        let mut left = 150 + 17;
        while left > 0 {
            frames(cx, pane, 17);
            left -= 17;
            let now = at(cx, pane, row);
            assert!((now - before).abs() < row / 2.0, "the pane jumped from {before} to {now}");
            before = now;
        }
        assert_eq!(shift(cx, pane), 0.0, "at rest on a row");
        let total = at(cx, pane, row) - start;
        assert!((total - sent).abs() <= row / 2.0 + 0.01, "the nearest row to where the fling ended: {total} of {sent}");
        assert!(!cx.update(|cx| pane.view.read(cx).smooth.active()), "and nothing asks for frames any more");
    });
}

#[gpui_kit::test]
fn a_fling_that_runs_into_the_top_pulls_the_pane_a_little_and_it_comes_back(cx: &mut TestAppContext) {
    with_smooth_pane(cx, 1210, true, |cx, pane| {
        let row = pane.row(cx);
        let top = history(cx, pane);
        assert!(top > 20, "the pane has a history ({top})");
        // A few rows from the top, by whole rows; then a fling that goes well past it.
        points(cx, pane, (top as f32 - 3.0) * row);
        frames(cx, pane, 400);
        assert_eq!((pane.up(cx), shift(cx, pane)), (top - 3, 0.0));
        let mut most = 0.0f32;
        for dy in fling(80.0) {
            points(cx, pane, dy);
            frames(cx, pane, 17);
            let pulled = shift(cx, pane);
            assert!(pulled <= 24.0 + 1e-3, "the pull is never longer than 24 points: {pulled}");
            assert!(pane.up(cx) <= top, "no row comes in past the top of the history");
            most = most.max(pulled);
        }
        assert!(most > 10.0, "the pane gave a little at the end of the history: {most}");
        frames(cx, pane, 250 + 17);
        assert_eq!((pane.up(cx), shift(cx, pane)), (top, 0.0), "back on the first row of the history");
    });
}

#[gpui_kit::test]
fn a_fling_that_runs_into_the_live_screen_does_not_pull_without_the_switch(cx: &mut TestAppContext) {
    with_smooth_pane(cx, 1220, false, |cx, pane| {
        let row = pane.row(cx);
        points(cx, pane, 5.0 * row);
        frames(cx, pane, 400);
        for dy in fling(-80.0) {
            points(cx, pane, dy);
            frames(cx, pane, 17);
            assert!(shift(cx, pane) >= 0.0, "nothing is pulled past the live screen while the switch is off: {}", shift(cx, pane));
        }
        frames(cx, pane, 250 + 17);
        assert_eq!((pane.up(cx), shift(cx, pane)), (0, 0.0), "the live screen, on its row");
    });
}
