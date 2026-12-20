//! The restart for an update does not drop the words that a talk kept for the person to put in (`dictation_leave.rs`). They are held by their pane alone (over a Thread's field or over a program's
//! screen), and the quit that comes of the restart asks nothing, so the update that goes by itself waits for them until they are put in or let go of, and the card's `Update when idle` waits for them
//! too; neither of those asks anything, for nobody pressed for it and a question that nobody answers must never be answered by the next look. A press on `Restart` is the person's own word, and it asks as
//! a quit does, after the text that was changed, the review comments and the words of a call: the first press says how many panes keep words and begins nothing, the press after the time to read it goes
//! on, and any press that is not that one leaves the restart unbegun and every word where it was. The windows are GPUI's test platform on folders of the test's own with no zip and no build in them, as in
//! `update_call_tests`: a step that is begun stops at once and says why. The words are kept over the screen of the pane `1` that `open` makes, the way `keep_screen_words` keeps what a talk could not type.

use super::update_auto_window_tests::{open, phase, settle};
use super::update_told::Act;
use super::update_window::Phase;
use super::*;
use crate::win_install::says::Language;
use gpui_kit::{AnyWindowHandle, Entity, TestAppContext};
use std::time::Duration;

const READY: Phase = Phase::Ready(Language::Same);
const WORDS: &str = "git status";

/// The window says that it can be seen, or cannot (what the platform tells it when it is minimized, hidden or behind every other window).
fn seen(cx: &mut TestAppContext, view: &Entity<Workspace>, in_sight: bool) {
    cx.update(|cx| view.update(cx, |ws, cx| ws.update_auto_seen(in_sight, cx)));
}

/// The wait that the window looks again after.
fn tick(cx: &mut TestAppContext) {
    cx.executor().advance_clock(Duration::from_secs(3));
    cx.run_until_parked();
}

/// A talk kept `words` over the screen of the pane `1`, after those it kept before.
fn keep(cx: &mut TestAppContext, view: &Entity<Workspace>, words: &str) {
    assert!(cx.update(|cx| view.update(cx, |ws, cx| ws.keep_screen_words(1, words, cx))), "the pane keeps them");
}

/// What the pane `1` keeps over its screen.
fn on_the_screen(cx: &mut TestAppContext, view: &Entity<Workspace>) -> Option<String> {
    cx.update(|cx| view.read(cx).screen_words_for_test(1))
}

/// `Dismiss`, as its cross does it.
fn let_go(cx: &mut TestAppContext, view: &Entity<Workspace>) {
    assert!(cx.update(|cx| view.update(cx, |ws, cx| ws.dismiss_screen_words_for_test(1, cx))), "there were words to let go of");
}

/// The conversation holds `words` with the Thread of the pane `1`.
fn hold(cx: &mut TestAppContext, view: &Entity<Workspace>, words: &str) {
    cx.update(|cx| view.update(cx, |ws, _| ws.voice_hold_unsent(Some(1), "Codex", Some(words))));
}

/// A review in the window with `waiting` comments that are not on a prompt and `sent` that are.
fn review(cx: &mut TestAppContext, view: &Entity<Workspace>, waiting: usize, sent: usize) {
    cx.update(|cx| view.update(cx, |ws, _| ws.review_for_test(PathBuf::from("/some/project"), waiting, sent)));
}

/// A press on `Restart`, which is what the button of the card does (the row of Cursio on the Updates page asks the window for the same).
fn restart(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>) {
    handle.update(cx, |_, window, cx| view.update(cx, |ws, cx| ws.update_from_settings(Act::Restart, window, cx))).expect("the window is open");
}

/// The time to read what was asked goes by (and a longer one lets it lapse).
fn time_goes_by(cx: &mut TestAppContext, view: &Entity<Workspace>, by: Duration) {
    cx.update(|cx| view.update(cx, |ws, _| ws.age_quit_confirm_for_test(by)));
}

/// Every note that a pane of the window says: what stands asked.
fn asked(cx: &mut TestAppContext, view: &Entity<Workspace>) -> Vec<String> {
    cx.update(|cx| view.read(cx).notes_for_test())
}

/// The question about the words that a talk kept stands.
fn kept_is_asked(cx: &mut TestAppContext, view: &Entity<Workspace>) -> bool {
    let notes = asked(cx, view);
    (1..=4).any(|panes| notes.iter().any(|note| note.contains(&Workspace::kept_words_question_for_test(panes))))
}

/// A press on `Restart` asks about the words that a talk kept, since the quit that comes of the restart would let them go unasked, and the press after the time to read the question goes on.
#[gpui_kit::test]
fn a_press_on_restart_asks_about_the_words_a_talk_kept_and_the_press_after_the_reading_goes_on(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, "kept-restart", "install_updates = false\n", Some(READY), true);
    keep(cx, &view, WORDS);
    restart(cx, handle, &view);
    assert_eq!(phase(cx, &view), Some(READY), "the first press asks and begins nothing");
    assert!(kept_is_asked(cx, &view), "the question names the words: {:?}", asked(cx, &view));
    restart(cx, handle, &view);
    assert_eq!(phase(cx, &view), Some(READY), "a double press is no answer");
    assert_eq!(on_the_screen(cx, &view).as_deref(), Some(WORDS), "and the words are kept, as they were");
    time_goes_by(cx, &view, Duration::from_secs(1));
    restart(cx, handle, &view);
    assert_eq!(phase(cx, &view), Some(Phase::Leaving), "the press after the time to read it begins the restart");
    assert!(!kept_is_asked(cx, &view), "and the question is not left standing: {:?}", asked(cx, &view));
    // The folders of the test hold no build: the step stops and says why, which shows that it began.
    settle(cx, handle);
    assert!(matches!(phase(cx, &view), Some(Phase::Failed(_))), "{:?}", phase(cx, &view));
}

/// A press that is not the answer, one that comes after the question lapsed, and one that finds other words, begin nothing: the restart waits for an explicit yes to the words that were read.
#[gpui_kit::test]
fn a_press_that_is_not_the_answer_begins_no_restart_and_leaves_every_word_where_it_is(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, "kept-cancel", "install_updates = false\n", Some(READY), true);
    keep(cx, &view, WORDS);
    restart(cx, handle, &view);
    // The question was left, and it lapsed: the press after that is a question again and never a yes.
    time_goes_by(cx, &view, Duration::from_secs(7));
    restart(cx, handle, &view);
    assert_eq!(phase(cx, &view), Some(READY), "a question that was left is asked again");
    assert!(kept_is_asked(cx, &view), "{:?}", asked(cx, &view));
    assert_eq!(on_the_screen(cx, &view).as_deref(), Some(WORDS), "the same words");
    // A late talk keeps more words before the press that would have been the answer: the yes would be for words that nobody read.
    time_goes_by(cx, &view, Duration::from_secs(1));
    keep(cx, &view, "and run it");
    restart(cx, handle, &view);
    assert_eq!(phase(cx, &view), Some(READY), "it asks about the words that are there now");
    assert_eq!(on_the_screen(cx, &view).as_deref(), Some("git status and run it"), "and nothing of what was said is lost");
    settle(cx, handle);
    assert_eq!(phase(cx, &view), Some(READY), "nothing began");
}

/// A cancelled question is retried once: the press after the time to read the new question is its answer, and the words that stood meanwhile are those that the retry names.
#[gpui_kit::test]
fn the_retry_after_a_question_that_was_left_goes_once(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, "kept-retry", "install_updates = false\n", Some(READY), true);
    keep(cx, &view, WORDS);
    restart(cx, handle, &view);
    time_goes_by(cx, &view, Duration::from_secs(7));
    restart(cx, handle, &view);
    assert_eq!(phase(cx, &view), Some(READY), "the retry asks again");
    time_goes_by(cx, &view, Duration::from_secs(1));
    restart(cx, handle, &view);
    assert_eq!(phase(cx, &view), Some(Phase::Leaving), "and its answer begins the restart");
    settle(cx, handle);
}

/// The text that was changed and the review comments are asked about first, the words of a call after them and the words that a talk kept last, and each yes is asked for once: a press that leaves
/// the last one unanswered has dropped nothing of the others.
#[gpui_kit::test]
fn the_words_a_talk_kept_are_asked_about_last_and_each_yes_is_asked_for_once(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, "kept-order", "install_updates = false\n", Some(READY), true);
    review(cx, &view, 2, 1);
    hold(cx, &view, "fix the parser");
    keep(cx, &view, WORDS);
    restart(cx, handle, &view);
    assert!(!asked(cx, &view).is_empty() && !kept_is_asked(cx, &view), "the comments are asked about first, and the words that a talk kept are not asked about yet: {:?}", asked(cx, &view));
    time_goes_by(cx, &view, Duration::from_secs(1));
    restart(cx, handle, &view);
    assert_eq!(phase(cx, &view), Some(READY), "the yes to the comments begins nothing: the words of the call are asked about next");
    assert!(asked(cx, &view).iter().any(|note| note.contains("Codex")), "{:?}", asked(cx, &view));
    time_goes_by(cx, &view, Duration::from_secs(1));
    restart(cx, handle, &view);
    assert_eq!(phase(cx, &view), Some(READY), "the yes to the call begins nothing either: the words that a talk kept are asked about next");
    assert!(kept_is_asked(cx, &view), "{:?}", asked(cx, &view));
    assert_eq!(on_the_screen(cx, &view).as_deref(), Some(WORDS), "and they are still kept");
    time_goes_by(cx, &view, Duration::from_secs(1));
    restart(cx, handle, &view);
    assert_eq!(phase(cx, &view), Some(Phase::Leaving), "none of the others is asked about again, and the yes to the last begins the restart");
    settle(cx, handle);
}

#[gpui_kit::test]
fn a_press_on_restart_asks_nothing_once_the_words_were_let_go(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, "kept-none", "install_updates = false\n", Some(READY), true);
    keep(cx, &view, WORDS);
    let_go(cx, &view);
    restart(cx, handle, &view);
    assert_eq!(phase(cx, &view), Some(Phase::Leaving), "the first press begins the restart");
    assert!(!kept_is_asked(cx, &view), "no question stands: {:?}", asked(cx, &view));
    settle(cx, handle);
}

/// The switch that nobody pressed for waits for the words, through every look, and asks nothing: a question that nobody answers would be answered by the next look at the same moment.
#[gpui_kit::test]
fn the_switch_waits_for_the_words_a_talk_kept_through_every_look_and_goes_once_they_are_let_go(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, "kept-wait", "install_updates = true\n", Some(READY), true);
    keep(cx, &view, WORDS);
    // Out of sight is when the switch goes, and nobody is at the window: the new build would drop the words with no one to ask.
    seen(cx, &view, false);
    assert_eq!(phase(cx, &view), Some(READY), "the window cannot be seen, and still the build waits");
    for look in 1..=4 {
        tick(cx);
        assert_eq!(phase(cx, &view), Some(READY), "look {look}: the words are still there, and the build still waits");
        assert!(!kept_is_asked(cx, &view), "look {look}: nobody pressed, so nothing is asked: {:?}", asked(cx, &view));
        assert_eq!(on_the_screen(cx, &view).as_deref(), Some(WORDS), "look {look}: kept exactly as they were");
    }
    let_go(cx, &view);
    tick(cx);
    settle(cx, handle);
    // The folders of the test hold no build: the step stops and says why, which shows that it began.
    assert!(matches!(phase(cx, &view), Some(Phase::Failed(_))), "the words are gone: the build was started ({:?})", phase(cx, &view));
}

#[gpui_kit::test]
fn the_start_that_waits_for_the_agents_alone_waits_for_the_words_a_talk_kept_too(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, "kept-card", "install_updates = false\n", Some(READY), true);
    keep(cx, &view, WORDS);
    cx.update(|cx| view.update(cx, |ws, cx| ws.update_restart_when_idle(cx)));
    assert_eq!(phase(cx, &view), Some(READY), "no agent is at work, and the build still waits for the words");
    assert!(cx.update(|cx| view.read(cx).update.when_idle.is_some()), "the window looks again for the end of it");
    for look in 1..=3 {
        tick(cx);
        assert_eq!(phase(cx, &view), Some(READY), "look {look}: still waiting");
        assert!(!kept_is_asked(cx, &view), "look {look}: nothing is asked, for nobody pressed: {:?}", asked(cx, &view));
    }
    assert_eq!(on_the_screen(cx, &view).as_deref(), Some(WORDS), "and the words are as they were");
    let_go(cx, &view);
    tick(cx);
    settle(cx, handle);
    assert!(matches!(phase(cx, &view), Some(Phase::Failed(_))), "the words are gone: the build was started ({:?})", phase(cx, &view));
}
