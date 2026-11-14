//! The windows of the rail (the pill, the card, the bubble) move by steps that the app takes between two updates, with a timer of its own and no
//! element to ask `widgets::moves` of, so they went on gliding and fading for someone who had asked the system for less motion. They ask now: with
//! Reduce motion a panel is where it is to be, whole, in one step, and one that is put away is gone at once. A test has no system window to move
//! (`Panel::native` is none), so what is asked here is the plan of the move, which both ways of it are made from.

use super::*;
use gpui_kit::TestAppContext;

fn look(x: f64) -> PanelLook {
    PanelLook { frame: Frame { x, y: 40.0, w: 56.0, h: 300.0 }, shapes: Vec::new(), parts: None }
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
fn a_rail_window_comes_by_its_steps_and_under_reduce_motion_in_one(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let (from, to) = (look(-26.0), look(10.0));
    let moving = way(&from, &to, STEPS);
    assert_eq!(moving.len(), STEPS, "with motion it goes by its steps");
    assert!((moving[0].frame.x - from.frame.x).abs() < (to.frame.x - from.frame.x).abs(), "and the first of them is not the end");
    assert!(leaves_moving(true) && !leaves_moving(false), "a panel that is put away goes moving when it is asked to");
    without_motion(cx, || {
        let one = way(&from, &to, STEPS);
        assert_eq!(one.len(), 1, "under Reduce motion it is there in one step, not nine");
        assert!((one[0].frame.x - to.frame.x).abs() < 1e-9 && one[0].shapes == to.shapes, "and the step is the end: {:?}", one[0].frame);
        assert!(!leaves_moving(true), "a panel that is put away is gone at once, though it was asked to go moving");
        assert!(!leaves_moving(false));
    });
    assert_eq!(way(&from, &to, STEPS).len(), STEPS, "and with motion again it goes by its steps");
}
