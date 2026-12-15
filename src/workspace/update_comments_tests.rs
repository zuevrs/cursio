//! The update that goes by itself does not put away review comments that only the window holds. They are kept in no file, and a start that nobody is at (the window out of sight, the person away)
//! has no one to ask, so the new build waits for them as it waits for a turn and a question: until they are added to a prompt or put away. The same for the start that `Update when idle` of the
//! card asks for, which waits for the agents alone and still never takes them. A press on `Restart` is the person's own word, and it asks as a quit does: the first press says how many go and
//! begins nothing, and the press after the time to read it goes on. The windows are GPUI's test platform on folders of the test's own with no zip and no build in them, as in
//! `update_busy_tests`: a step that is begun stops at once and says why.

use super::update_auto_window_tests::{open, phase, settle};
use super::update_told::Act;
use super::update_window::{Busy, Phase, Quiet, wait_words};
use super::*;
use crate::win_install::says::Language;
use gpui_kit::{AnyWindowHandle, Entity, TestAppContext};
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

/// A press on `Restart`, which is what the button of the card does (the row of Cursio on the Updates page asks the window for the same).
fn restart(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>) {
    handle.update(cx, |_, window, cx| view.update(cx, |ws, cx| ws.update_from_settings(Act::Restart, window, cx))).expect("the window is open");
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

/// A press on `Restart` is the person's own word, but the quit that comes of it asks nothing, so the comments would go unasked: the window asks, as a quit does, and the press after the time to read
/// the question goes on.
#[gpui_kit::test]
fn a_press_on_restart_asks_about_review_comments_that_no_prompt_has_taken_and_the_press_after_the_reading_goes_on(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, "comments-restart", "install_updates = false\n", Some(READY), true);
    review(cx, &view, 2, 1);
    restart(cx, handle, &view);
    assert_eq!(phase(cx, &view), Some(READY), "the first press asks and begins nothing");
    let said = cx.update(|cx| view.read(cx).notes_for_test());
    assert!(said.len() == 1 && said[0].contains("2 comments"), "the question counts the comments that are not on a prompt, and the one that is, is not among them: {said:?}");
    restart(cx, handle, &view);
    assert_eq!(phase(cx, &view), Some(READY), "a double press is no answer");
    assert_eq!(cx.update(|cx| view.read(cx).comments_waiting()), 2, "and the comments are kept");
    cx.update(|cx| view.update(cx, |ws, _| ws.age_quit_confirm_for_test(Duration::from_secs(1))));
    restart(cx, handle, &view);
    assert_eq!(phase(cx, &view), Some(Phase::Leaving), "the press after the time to read it begins the restart");
    assert!(cx.update(|cx| view.read(cx).notes_for_test()).is_empty(), "and the question is not left standing");
    // The folders of the test hold no build: the step stops and says why, which shows that it began.
    settle(cx, handle);
    assert!(matches!(phase(cx, &view), Some(Phase::Failed(_))), "{:?}", phase(cx, &view));
}

/// Nothing is asked where nothing is lost: no comment at all, or comments that are on a prompt already.
#[gpui_kit::test]
fn a_press_on_restart_asks_nothing_where_no_comment_is_lost(cx: &mut TestAppContext) {
    for (name, waiting, sent) in [("comments-restart-none", 0, 0), ("comments-restart-sent", 0, 3)] {
        // One window holds the window lock at a time: each is let go of before the next one is opened.
        let (guard, handle, view) = open(cx, name, "install_updates = false\n", Some(READY), true);
        review(cx, &view, waiting, sent);
        restart(cx, handle, &view);
        assert_eq!(phase(cx, &view), Some(Phase::Leaving), "{name}: the first press begins the restart");
        assert!(cx.update(|cx| view.read(cx).notes_for_test()).is_empty(), "{name}: no question stands");
        settle(cx, handle);
        drop(guard);
    }
}
