//! The update that goes by itself does not put away review comments that only the window holds. They are kept in no file, and a start that nobody is at (the window out of sight, the person away)
//! has no one to ask, so the new build waits for them as it waits for a turn and a question: until they are added to a prompt or put away. The same for the start that `Update when idle` of the
//! card asks for, which waits for the agents alone and still never takes them. The windows are GPUI's test platform on folders of the test's own with no zip and no build in them, as in
//! `update_busy_tests`: a step that is begun stops at once and says why.

use super::update_auto_window_tests::{open, phase, settle};
use super::update_window::{Busy, Phase, Quiet, wait_words};
use super::*;
use crate::win_install::says::Language;
use gpui_kit::{Entity, TestAppContext};
use std::time::Duration;

const READY: Phase = Phase::Ready(Language::Same);

/// The window says that it can be seen, or cannot (what the platform tells it when it is minimized, hidden or behind every other window).
fn seen(cx: &mut TestAppContext, view: &Entity<Workspace>, in_sight: bool) {
    cx.update(|cx| view.update(cx, |ws, cx| ws.update_auto_seen(in_sight, cx)));
}

/// The wait that the window looks again after.
fn tick(cx: &mut TestAppContext) {
    cx.executor().advance_clock(Duration::from_secs(3));
    cx.run_until_parked();
}

/// A review in the window with `waiting` comments that are not on a prompt and `sent` that are.
fn review(cx: &mut TestAppContext, view: &Entity<Workspace>, waiting: usize, sent: usize) {
    cx.update(|cx| view.update(cx, |ws, _| ws.review_for_test(PathBuf::from("/some/project"), waiting, sent)));
}

/// The review is put away, as `Discard` of its bar does.
fn put_away(cx: &mut TestAppContext, view: &Entity<Workspace>) {
    cx.update(|cx| view.update(cx, |ws, _| ws.files.card.review = None));
}

#[test]
fn the_wait_names_review_comments_after_the_agents_and_before_the_quiet() {
    let comments = Busy { unsent: true, ..Busy::default() };
    assert!(!comments.idle(), "review comments hold the update back");
    for quiet in [Quiet::Agents, Quiet::Everything] {
        let words = wait_words(comments, quiet);
        assert_ne!(words, wait_words(Busy::default(), quiet), "{quiet:?}: its own line, and not the one of nothing holding it");
        assert_eq!(words, wait_words(Busy { unsent: true, running: true, touched: true, ..Busy::default() }, quiet), "{quiet:?}: said the same whatever else is going on");
        assert_eq!(wait_words(Busy { working: true, ..comments }, quiet), wait_words(Busy { working: true, ..Busy::default() }, quiet), "{quiet:?}: a turn is said first");
        assert_eq!(wait_words(Busy { asking: true, ..comments }, quiet), wait_words(Busy { asking: true, ..Busy::default() }, quiet), "{quiet:?}: a question is said first");
    }
}

#[gpui_kit::test]
fn the_switch_waits_for_review_comments_that_no_prompt_has_taken_and_goes_once_they_are_put_away(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, "comments-wait", "install_updates = true\n", Some(READY), true);
    review(cx, &view, 2, 1);
    // Out of sight is when the switch goes, and nobody is at the window: the new build would put the two comments away with no one to ask.
    seen(cx, &view, false);
    assert_eq!(phase(cx, &view), Some(READY), "the window cannot be seen, and still the build waits");
    tick(cx);
    assert_eq!(phase(cx, &view), Some(READY), "it was looked at again, and the comments are still there");
    assert_eq!(cx.update(|cx| view.read(cx).comments_waiting()), 2, "the comments are kept while the build waits");
    put_away(cx, &view);
    tick(cx);
    settle(cx, handle);
    // The folders of the test hold no build: the step stops and says why, which shows that it began.
    assert!(matches!(phase(cx, &view), Some(Phase::Failed(_))), "the comments are gone: the build was started ({:?})", phase(cx, &view));
}

#[gpui_kit::test]
fn comments_that_are_on_a_prompt_already_hold_nothing_back(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, "comments-sent", "install_updates = true\n", Some(READY), true);
    review(cx, &view, 0, 3);
    seen(cx, &view, false);
    settle(cx, handle);
    assert!(matches!(phase(cx, &view), Some(Phase::Failed(_))), "every comment is on a prompt, so nothing is lost with the window: the build was started ({:?})", phase(cx, &view));
}

#[gpui_kit::test]
fn the_start_that_waits_for_the_agents_alone_waits_for_review_comments_too_and_the_card_says_so(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, "comments-card", "install_updates = false\n", Some(READY), true);
    review(cx, &view, 1, 0);
    cx.update(|cx| view.update(cx, |ws, cx| ws.update_restart_when_idle(cx)));
    assert_eq!(phase(cx, &view), Some(READY), "no agent is at work, and the build still waits for the comment");
    assert!(cx.update(|cx| view.read(cx).update.when_idle.is_some()), "the window looks again for the end of it");
    let held = cx.update(|cx| view.read(cx).update_agents_busy(cx));
    assert!(held.unsent && !held.working && !held.asking, "what holds it is the comment: {held:?}");
    assert_eq!(wait_words(held, Quiet::Agents), wait_words(Busy { unsent: true, ..Busy::default() }, Quiet::Agents), "and the card says so");
    tick(cx);
    assert_eq!(phase(cx, &view), Some(READY), "still waiting after a look");
    put_away(cx, &view);
    tick(cx);
    settle(cx, handle);
    assert!(matches!(phase(cx, &view), Some(Phase::Failed(_))), "the comment is gone: the build was started ({:?})", phase(cx, &view));
}
