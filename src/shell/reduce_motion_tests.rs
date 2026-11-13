//! The window that drops from the top of the screen (`SummonStyle::Dropdown`) is moved by frames that the app places with a timer of its own, and it
//! dropped and rose for someone who had asked the system for less motion. It asks now: with Reduce motion it is placed in one step, down and up. A test
//! has no system window to move, so what is asked here is the frames of each way, which the slides are made from.

use super::*;
use gpui_kit::TestAppContext;

fn frame(y: f64) -> Frame {
    Frame { x: 0.0, y, w: 1440.0, h: 400.0 }
}

/// Motion is off for `body` (the system asked for less) and on again after it, also when it fails. The flag is the process's, so a test takes its
/// window first (the lock that the window tests share) and only then turns motion off: another test that is running would lose its motion.
fn without_motion(cx: &mut TestAppContext, body: impl FnOnce()) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        cx.set_reduce_motion(true);
        widgets::follow_the_system(cx);
    });
    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(body));
    cx.update(|cx| {
        cx.set_reduce_motion(false);
        widgets::follow_the_system(cx);
    });
    if let Err(panic) = outcome {
        std::panic::resume_unwind(panic);
    }
}

#[gpui_kit::test]
fn the_dropped_window_slides_by_its_frames_and_under_reduce_motion_is_placed_in_one(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let (hidden, shown) = (frame(900.0), frame(500.0));
    let down = slide_frames(hidden, shown, 14);
    assert_eq!(down.len(), 14, "with motion the window drops by 14 frames");
    assert_eq!(down.last(), Some(&shown), "and the last of them is where it stays");
    let up = leave_frames(shown, hidden);
    assert_eq!((up.len(), up.last()), (10, Some(&hidden)), "and rises by ten, the last of them out of sight");
    without_motion(cx, || {
        assert_eq!(slide_frames(hidden, shown, 14), vec![shown], "under Reduce motion it is placed where it stays, once");
        assert_eq!(leave_frames(shown, hidden), vec![hidden], "and it leaves in one step, out of sight");
    });
    assert_eq!(slide_frames(hidden, shown, 14).len(), 14, "and with motion again it drops by its frames");
}
