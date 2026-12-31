//! The window is drawn again at the second a window of a plan resets, and for no longer than a look or two after it (`look_at_limits_at`): the ring, the pieces at the foot of the list, the line under a Thread's field
//! and a card that stays open leave the window out at that second (`Limits::live`), and nothing else tells a window that sits idle to draw them. What is held tells when each window resets, so nothing is read or
//! asked for it. GPUI's test window over a workspace that has no tab; what Codex told and the clock are the test's own, and the person's accounts are never read.

use super::door_tests::quiet_workspace;
use super::limit_continue_window_tests::no_accounts;
use super::popover_kit::window;
use super::*;
use crate::limits::{Limits, Window as Plan};
use crate::testkit::limits::{answer_in_test, clock_in_test};
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::cell::Cell;
use std::rc::Rc;

const NOW: i64 = 1_800_000_000;

/// How many times the window was told to draw itself again by a look at the limits at `now`, which is what its tick does.
fn drawn_by_a_look(cx: &mut TestAppContext, handle: AnyWindowHandle, ws: &Entity<Workspace>, now: i64) -> usize {
    let seen = Rc::new(Cell::new(0));
    let counted = seen.clone();
    let watching = cx.update(|cx| cx.observe(ws, move |_, _| counted.set(counted.get() + 1)));
    handle.update(cx, |_, window, cx| ws.update(cx, |ws, cx| ws.look_at_limits_at(now, window, cx))).expect("the window is open");
    cx.run_until_parked();
    drop(watching);
    seen.get()
}

#[gpui_kit::test]
fn an_idle_window_is_drawn_again_at_the_second_a_window_of_a_plan_resets_and_not_before_or_long_after(cx: &mut TestAppContext) {
    let _clock = clock_in_test(NOW);
    let _store = no_accounts("limit-reset-look");
    // Codex told its 5 hours: forty per cent of them used, resetting a hundred seconds on.
    let told = Limits { pools: Vec::new(), five_hour: Some(Plan { used: 40.0, resets_at: NOW + 100 }), week: None, month: None, seen_at: NOW, plan: None };
    let _answering = answer_in_test(Ok(told));
    assert!(crate::limits::ask_now("Codex"), "Codex is asked on the login in use, and answers at once");
    assert!(crate::limits::reset_between(NOW + 99, NOW + 100), "what is held has the window, and the second of its reset is found");
    let (_guard, handle, ws) = window(cx, |window, cx| quiet_workspace(window, cx));
    // The first look settles what a window does once, whatever the limits are.
    drawn_by_a_look(cx, handle, &ws, NOW);

    assert_eq!(drawn_by_a_look(cx, handle, &ws, NOW + 50), 0, "a window that runs is drawn as it was");
    assert_eq!(drawn_by_a_look(cx, handle, &ws, NOW + 99), 0, "and so it is the second before");
    assert!(drawn_by_a_look(cx, handle, &ws, NOW + 100) > 0, "at the second it resets the window is drawn again, with nothing pressed and nothing read");
    // A look that comes a second late does not miss it, and one that comes later than the beat of the window does not draw for a window that was left out already.
    assert!(drawn_by_a_look(cx, handle, &ws, NOW + 101) > 0, "a look that is a second late finds the reset still");
    assert_eq!(drawn_by_a_look(cx, handle, &ws, NOW + 103), 0, "and a window that ran out three seconds before is not drawn again for it, look after look");
    assert_eq!(drawn_by_a_look(cx, handle, &ws, NOW + 3_600), 0);
}
