//! A window that is drawn for longer than the wall-clock bound ends its test where it is drawn (fix139, b405 b; the bound is
//! `testkit/wall.rs`, and it is asked by every element that a window names for the scripts, `probe::mark`).
//!
//! `testkit::wall::tests` pins the bound itself. This is the other half: that a real window of the app asks it at every draw, and that a
//! test that is stopped by it is stopped with the plain message and not left standing, in the window and not only in a bare call.

use super::fuzz_found_tests::a_window_of_tabs;
use super::rest_asks_window_tests::park;
use super::*;
use crate::testkit::wall;
use gpui_kit::TestAppContext;
use gpui_kit::test::TestWindowExt as _;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::time::Duration;

#[gpui_kit::test]
fn a_window_that_is_drawn_after_the_bound_is_stopped_in_its_draw_with_a_message_that_names_the_test(cx: &mut TestAppContext) {
    let (guard, handle, _view) = a_window_of_tabs(cx, 2, 0, 100);
    // In time: the draw goes on.
    {
        let _moved = wall::move_bound(Duration::from_secs(60), Duration::from_secs(59));
        cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
    }
    // Too late: the same draw is the one that ends the test.
    let why = {
        let _moved = wall::move_bound(Duration::from_secs(60), Duration::from_secs(61));
        catch_unwind(AssertUnwindSafe(|| {
            let _ = cx.update_window(handle, |_, window, cx| window.render_frame(cx));
        }))
        .expect_err("a draw that is 61 s after the first, against a bound of 60 s, ends the test")
    };
    let message = why.downcast_ref::<String>().cloned().or_else(|| why.downcast_ref::<&str>().map(|text| text.to_string())).unwrap_or_default();
    let test = std::thread::current().name().expect("a test has a name").to_string();
    assert!(message.contains(&test) && message.contains("has drawn windows for 61 s") && message.contains("its bound is 60 s"), "{message}");
    let _ = park(cx);
    drop(guard);
}
