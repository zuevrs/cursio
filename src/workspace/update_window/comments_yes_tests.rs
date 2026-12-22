//! The yes to the review comments that no prompt has taken, as the press that begins a restart keeps it while the questions after them are asked (`restart_comments_answered`), through the press itself
//! (`Act::Restart`, what the button of the card does): a question that was left lapses, the yes lapses with the question that came after it, and a comment that came after the yes is asked about, where one
//! that went away is not. The windows are GPUI's test platform on folders of the test's own with no zip and no build in them: a step that is begun stops at once and says why.

use super::*;
use crate::workspace::update_auto_window_tests::{open, phase, settle};
use crate::workspace::update_told::Act;
use gpui_kit::{AnyWindowHandle, Entity, TestAppContext};
use std::time::Duration;

const READY: Phase = Phase::Ready(Language::Same);

/// A review in the window with `waiting` comments that are not on a prompt and `sent` that are.
fn review(cx: &mut TestAppContext, view: &Entity<Workspace>, waiting: usize, sent: usize) {
    cx.update(|cx| view.update(cx, |ws, _| ws.review_for_test(std::path::PathBuf::from("/some/project"), waiting, sent)));
}

/// The words of a spoken call that were not sent, held for the Thread of the pane `1`: the question that comes after the comments.
fn hold(cx: &mut TestAppContext, view: &Entity<Workspace>) {
    cx.update(|cx| view.update(cx, |ws, _| ws.voice_hold_unsent(Some(1), "Codex", Some("fix the parser"))));
}

/// A comment more in the review: the words of one that waits, said again.
fn one_more_comment(cx: &mut TestAppContext, view: &Entity<Workspace>) {
    cx.update(|cx| {
        view.update(cx, |ws, _| {
            let review = ws.files.card.review.as_mut().expect("the review is there");
            let again = review.comments.iter().find(|comment| comment.is_ready()).expect("a comment waits").clone();
            review.comments.push(again);
        })
    });
}

/// The comment that came last is put away.
fn put_away_the_last(cx: &mut TestAppContext, view: &Entity<Workspace>) {
    cx.update(|cx| view.update(cx, |ws, _| drop(ws.files.card.review.as_mut().expect("the review is there").comments.pop())));
}

/// A press on `Restart`, which is what the button of the card does.
fn restart(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>) {
    handle.update(cx, |_, window, cx| view.update(cx, |ws, cx| ws.update_from_settings(Act::Restart, window, cx))).expect("the window is open");
}

/// The time to read what was asked goes by (and a longer one lets it lapse).
fn time_goes_by(cx: &mut TestAppContext, view: &Entity<Workspace>, by: Duration) {
    cx.update(|cx| view.update(cx, |ws, _| ws.age_quit_confirm_for_test(by)));
}

/// Whether a pane of the window says `words` as what stands asked.
fn says(cx: &mut TestAppContext, view: &Entity<Workspace>, words: &str) -> bool {
    cx.update(|cx| view.read(cx).notes_for_test()).iter().any(|note| note.contains(words))
}

/// A question about the comments that was left lapses as every question does: the press after it asks again and is never taken for the yes, and the press after the time to read the new one is.
#[gpui_kit::test]
fn a_question_about_comments_that_was_left_lapses_and_the_press_after_it_asks_again(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, "comments-lapse", "install_updates = false\n", Some(READY), true);
    review(cx, &view, 2, 1);
    restart(cx, handle, &view);
    assert!(says(cx, &view, "2 comments"), "the comments are asked about");
    time_goes_by(cx, &view, Duration::from_secs(7));
    restart(cx, handle, &view);
    assert_eq!(phase(cx, &view), Some(READY), "a question that was left is asked again");
    assert!(says(cx, &view, "2 comments"), "it is the same question");
    assert_eq!(cx.update(|cx| view.read(cx).comments_waiting()), 2, "and the comments are kept");
    time_goes_by(cx, &view, Duration::from_secs(1));
    restart(cx, handle, &view);
    assert_eq!(phase(cx, &view), Some(Phase::Leaving), "the press after the time to read the new question is its answer");
    settle(cx, handle);
}

/// The yes to the comments is for as long as a question is, and the question about the words of a call that comes after it is the one that is open: where the person leaves it, both lapse, and the
/// comments are asked about again before the words are.
#[gpui_kit::test]
fn the_yes_to_the_comments_lapses_with_the_question_that_came_after_it_and_they_are_asked_about_again(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, "comments-yes-lapse", "install_updates = false\n", Some(READY), true);
    review(cx, &view, 2, 1);
    hold(cx, &view);
    restart(cx, handle, &view);
    assert!(says(cx, &view, "2 comments"), "the comments are asked about first");
    time_goes_by(cx, &view, Duration::from_secs(1));
    restart(cx, handle, &view);
    assert_eq!(phase(cx, &view), Some(READY), "the yes to the comments begins nothing");
    assert!(says(cx, &view, "Codex") && !says(cx, &view, "2 comments"), "the words of the call are asked about next");
    // The person leaves it: the question about the words lapses, and so does the yes that was said before it.
    time_goes_by(cx, &view, Duration::from_secs(7));
    restart(cx, handle, &view);
    assert_eq!(phase(cx, &view), Some(READY), "a yes that lapsed is no yes");
    assert!(says(cx, &view, "2 comments") && !says(cx, &view, "Codex"), "the comments are asked about again, before the words");
    time_goes_by(cx, &view, Duration::from_secs(1));
    restart(cx, handle, &view);
    assert!(says(cx, &view, "Codex"), "their yes brings the words of the call again");
    time_goes_by(cx, &view, Duration::from_secs(1));
    restart(cx, handle, &view);
    assert_eq!(phase(cx, &view), Some(Phase::Leaving), "the comments are not asked about a third time, and the yes to the words begins the restart");
    settle(cx, handle);
}

/// A comment that was written after the yes was not part of it: it is asked about before the words of the call go on, with the comments that stand as they were. A comment that was put away since is less to
/// lose, and nothing is asked again for it.
#[gpui_kit::test]
fn a_comment_that_came_after_the_yes_is_asked_about_and_one_that_went_away_is_not(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, "comments-yes-new", "install_updates = false\n", Some(READY), true);
    review(cx, &view, 2, 1);
    hold(cx, &view);
    restart(cx, handle, &view);
    time_goes_by(cx, &view, Duration::from_secs(1));
    restart(cx, handle, &view);
    assert!(says(cx, &view, "Codex"), "the yes to the two comments brings the words of the call");
    // A comment is written while the words wait for their answer.
    one_more_comment(cx, &view);
    time_goes_by(cx, &view, Duration::from_secs(1));
    restart(cx, handle, &view);
    assert_eq!(phase(cx, &view), Some(READY), "nothing begins");
    assert!(says(cx, &view, "3 comments") && !says(cx, &view, "Codex"), "the yes was for two: the three are asked about");
    time_goes_by(cx, &view, Duration::from_secs(1));
    restart(cx, handle, &view);
    assert!(says(cx, &view, "Codex"), "the yes to the three brings the words of the call again");
    // The comment that came is put away again: it was in the yes, and now there is less of it.
    put_away_the_last(cx, &view);
    assert_eq!(cx.update(|cx| view.read(cx).comments_waiting()), 2);
    time_goes_by(cx, &view, Duration::from_secs(1));
    restart(cx, handle, &view);
    assert_eq!(phase(cx, &view), Some(Phase::Leaving), "the comments that stand as they were said yes to are not asked about again");
    settle(cx, handle);
}
