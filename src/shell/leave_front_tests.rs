//! The window forgets what it kept of what macOS lets Cursio record where it comes back to the front (`Shell::activation_changed`): the person may have been in System Settings, switching the screen
//! on or off, so that an answer from before the visit is not shown as news by the list of the screen button, and a look that was under way is not kept. Going away forgets nothing. The shell is GPUI's
//! test platform over a session that is closed, and the new program that tells the answer is the test's own (`screen::pretend_second`): nothing asks macOS.

use super::secure_input_tests::opened;
use super::*;
use crate::config::Config;
use crate::screen::Leave;
use crate::testkit::screen::{pretend_build, pretend_second};
use gpui_kit::{AnyWindowHandle, TestAppContext};

/// The window is put in front, as the system does when the person clicks on it: every window is told.
fn in_front(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    cx.update_window(handle, |_, window, _| window.activate_window()).expect("the window is open");
    cx.run_until_parked();
}

/// Nothing is in front: another program has the keyboard.
fn another_program(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    gpui_kit::VisualTestContext::from_window(handle, cx).deactivate_window();
    cx.run_until_parked();
}

#[gpui_kit::test]
fn coming_back_to_the_front_forgets_what_was_kept_of_what_macos_lets_cursio_record_and_going_away_forgets_nothing(cx: &mut TestAppContext) {
    let o = opened(cx, Config::default());
    in_front(cx, o.handle);
    pretend_build(None);
    pretend_second(Some(true));
    assert_eq!(crate::screen::no_told(), Leave::Restart, "the look is made, and kept for the next press");
    assert_eq!(crate::screen::no_kept(), Some(Leave::Restart));
    another_program(cx, o.handle);
    assert_eq!(crate::screen::no_kept(), Some(Leave::Restart), "another program in front forgets nothing");
    // The person comes back from System Settings: what was kept is of the time before.
    in_front(cx, o.handle);
    assert_eq!(crate::screen::no_kept(), None, "what was kept is forgotten when the window comes back, and the next press looks anew");
    pretend_second(None);
}
