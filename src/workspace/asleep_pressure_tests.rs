//! The wait for a Thread's agent when the system is short of memory (`asleep_watch.rs`: `quiet_wait`, `threads_to_let_go_after`, `let_quiet_threads_sleep`). The person's own wait is half an hour
//! by default, and a system that is short of memory asks for two minutes: a Thread that has been quiet that long is found, and every other reason that a Thread has to stay awake stands (the rule
//! is `asleep::decide`). Where the person said `off` nothing is found, whatever the system says. Time is the window's own clock (`widgets::advance_clock`), so no test waits.

use super::asleep_watch::quiet_wait;
use super::asleep_watch_tests::{a_thread, hear, minutes, thread_window};
use super::*;
use gpui_kit::{AnyWindowHandle, TestAppContext};

fn secs(count: u64) -> Duration {
    Duration::from_secs(count)
}

#[test]
fn the_shorter_of_the_persons_wait_and_the_systems_is_the_wait_and_off_stays_off() {
    assert_eq!(quiet_wait(Some(secs(30 * 60)), secs(120)), Some(secs(120)), "half an hour is longer than the system's two minutes");
    assert_eq!(quiet_wait(Some(secs(60)), secs(120)), Some(secs(60)), "a wait that the person made shorter stays as short");
    assert_eq!(quiet_wait(None, secs(120)), None, "off is the person's word: a system that is short of memory does not change it");
}

/// The panes that the window would ask to let their agents go, when a Thread is let go of after `after`.
fn found(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, after: Option<Duration>) -> Vec<PaneId> {
    cx.update_window(handle, |_, window, cx| {
        workspace.update(cx, |ws, cx| {
            let mut ids = ws.threads_to_let_go_after(after, window, cx);
            ids.sort();
            ids
        })
    })
    .expect("the window is open")
}

#[gpui_kit::test]
fn a_thread_that_was_quiet_for_three_minutes_is_found_by_the_wait_that_a_short_system_asks_and_not_by_the_persons_own(cx: &mut TestAppContext) {
    crate::notify::pretend_active(Some(false));
    let (_guard, handle, workspace) = thread_window(cx, &[91]);
    hear(cx, &workspace, 91, &a_thread(91));
    assert!(found(cx, handle, &workspace, Some(secs(120))).is_empty(), "the first look only learns what the Thread is");
    minutes(1);
    assert!(found(cx, handle, &workspace, Some(secs(120))).is_empty(), "one minute of quiet is not two");
    minutes(2);
    assert_eq!(found(cx, handle, &workspace, Some(secs(120))), [91], "three minutes of quiet, and nothing in the way");
    assert!(found(cx, handle, &workspace, Some(secs(30 * 60))).is_empty(), "the person's own wait is half an hour, and it is not over");
    assert!(found(cx, handle, &workspace, None).is_empty(), "off lets no Thread go");
    crate::notify::pretend_active(None);
}

#[gpui_kit::test]
fn the_thread_that_has_the_keyboard_of_the_window_in_front_is_not_found_whatever_the_wait(cx: &mut TestAppContext) {
    // The person is at the keyboard of the window that is in front, in this Thread: it is the one thing that is not quiet, however short the wait.
    crate::notify::pretend_active(Some(true));
    let (_guard, handle, workspace) = thread_window(cx, &[91, 92]);
    hear(cx, &workspace, 91, &a_thread(91));
    hear(cx, &workspace, 92, &a_thread(92));
    assert!(found(cx, handle, &workspace, Some(secs(120))).is_empty());
    minutes(5);
    assert_eq!(found(cx, handle, &workspace, Some(secs(120))), [92], "the Thread beside it is found, and the one that has the keyboard is not");
    crate::notify::pretend_active(None);
}
