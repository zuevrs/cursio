//! The restart for an update does not drop the words that a spoken conversation has not sent. They are kept by the window alone (nothing in a file or on a prompt holds them), and the quit that comes
//! of the restart asks nothing, so the update that goes by itself waits for them as it waits for a turn and a question, until they are sent or let go of, and the card's `Update when idle` waits for
//! them too. A press on `Restart` is the person's own word, and it asks as a quit does, after the text that was changed and the review comments: the first press names the call and begins nothing, the
//! press after the time to read it goes on, and any press that is not that one leaves the restart unbegun and the words as they were, for the same Thread. The window is told what the call holds as the
//! shell tells it at each look (`voice_hold_unsent`; `shell/call/tests/close_asks.rs`), so here it is told directly. The windows are GPUI's test platform on folders of the test's own with no zip and
//! no build in them, as in `update_comments_tests`: a step that is begun stops at once and says why.

use super::update_auto_window_tests::{open, phase, settle};
use super::update_told::Act;
use super::update_window::{Busy, Phase, Quiet, wait_words};
use super::*;
use crate::win_install::says::Language;
use gpui_kit::{AnyWindowHandle, Entity, TestAppContext};
use std::time::Duration;

const READY: Phase = Phase::Ready(Language::Same);
const WORDS: &str = "fix the parser";

/// The window says that it can be seen, or cannot (what the platform tells it when it is minimized, hidden or behind every other window).
fn seen(cx: &mut TestAppContext, view: &Entity<Workspace>, in_sight: bool) {
    cx.update(|cx| view.update(cx, |ws, cx| ws.update_auto_seen(in_sight, cx)));
}

/// The wait that the window looks again after.
fn tick(cx: &mut TestAppContext) {
    cx.executor().advance_clock(Duration::from_secs(3));
    cx.run_until_parked();
}

/// The conversation holds `words` with the Thread of the pane `1` (the pane that `open` makes), or holds nothing.
fn hold(cx: &mut TestAppContext, view: &Entity<Workspace>, words: Option<&str>) {
    cx.update(|cx| view.update(cx, |ws, _| ws.voice_hold_unsent(Some(1), "Codex", words)));
}

/// What the window was told that the conversation holds.
fn held(cx: &mut TestAppContext, view: &Entity<Workspace>) -> Option<(Option<PaneId>, String, String)> {
    cx.update(|cx| view.read(cx).unsent_for_test())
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

#[test]
fn the_wait_names_the_message_of_a_call_after_the_review_comments_and_before_the_quiet() {
    let call = Busy { call: true, ..Busy::default() };
    assert!(!call.idle(), "the words of a call hold the update back");
    for quiet in [Quiet::Agents, Quiet::Everything] {
        let words = wait_words(call, quiet);
        assert_ne!(words, wait_words(Busy::default(), quiet), "{quiet:?}: its own line, and not the one of nothing holding it");
        assert_ne!(words, wait_words(Busy { unsent: true, ..Busy::default() }, quiet), "{quiet:?}: and not the line of the review comments");
        assert_eq!(words, wait_words(Busy { call: true, running: true, touched: true, ..Busy::default() }, quiet), "{quiet:?}: said the same whatever else is going on");
        assert_eq!(wait_words(Busy { unsent: true, ..call }, quiet), wait_words(Busy { unsent: true, ..Busy::default() }, quiet), "{quiet:?}: the review comments are said first");
        assert_eq!(wait_words(Busy { working: true, ..call }, quiet), wait_words(Busy { working: true, ..Busy::default() }, quiet), "{quiet:?}: a turn is said first");
        assert_eq!(wait_words(Busy { asking: true, ..call }, quiet), wait_words(Busy { asking: true, ..Busy::default() }, quiet), "{quiet:?}: a question is said first");
    }
}

#[gpui_kit::test]
fn the_switch_waits_for_the_words_of_a_call_that_were_not_sent_and_goes_once_they_are_let_go(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, "call-wait", "install_updates = true\n", Some(READY), true);
    hold(cx, &view, Some(WORDS));
    // Out of sight is when the switch goes, and nobody is at the window: the new build would drop the words with no one to ask.
    seen(cx, &view, false);
    assert_eq!(phase(cx, &view), Some(READY), "the window cannot be seen, and still the build waits");
    tick(cx);
    assert_eq!(phase(cx, &view), Some(READY), "it was looked at again, and the words are still there");
    assert_eq!(held(cx, &view), Some((Some(1), "Codex".to_string(), WORDS.to_string())), "kept exactly as they were, for the same Thread and the same agent");
    hold(cx, &view, None);
    tick(cx);
    settle(cx, handle);
    // The folders of the test hold no build: the step stops and says why, which shows that it began.
    assert!(matches!(phase(cx, &view), Some(Phase::Failed(_))), "the words are gone: the build was started ({:?})", phase(cx, &view));
}

#[gpui_kit::test]
fn the_start_that_waits_for_the_agents_alone_waits_for_the_words_too_and_the_card_says_so(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, "call-card", "install_updates = false\n", Some(READY), true);
    hold(cx, &view, Some(WORDS));
    cx.update(|cx| view.update(cx, |ws, cx| ws.update_restart_when_idle(cx)));
    assert_eq!(phase(cx, &view), Some(READY), "no agent is at work, and the build still waits for the words");
    assert!(cx.update(|cx| view.read(cx).update.when_idle.is_some()), "the window looks again for the end of it");
    let busy = cx.update(|cx| view.read(cx).update_agents_busy(cx));
    assert!(busy.call && !busy.working && !busy.asking && !busy.unsent, "what holds it is the call: {busy:?}");
    assert_eq!(wait_words(busy, Quiet::Agents), wait_words(Busy { call: true, ..Busy::default() }, Quiet::Agents), "and the card says so");
    tick(cx);
    assert_eq!(phase(cx, &view), Some(READY), "still waiting after a look");
    hold(cx, &view, None);
    tick(cx);
    settle(cx, handle);
    assert!(matches!(phase(cx, &view), Some(Phase::Failed(_))), "the words are gone: the build was started ({:?})", phase(cx, &view));
}

/// The quit that comes of a press on `Restart` asks nothing, so the words would go unasked: the window asks, as a quit does, and the press after the time to read the question goes on.
#[gpui_kit::test]
fn a_press_on_restart_asks_about_the_words_of_a_call_and_the_press_after_the_reading_goes_on(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, "call-restart", "install_updates = false\n", Some(READY), true);
    hold(cx, &view, Some(WORDS));
    restart(cx, handle, &view);
    assert_eq!(phase(cx, &view), Some(READY), "the first press asks and begins nothing");
    let said = asked(cx, &view);
    assert!(said.len() == 1 && said[0].contains("Codex"), "the question names the call: {said:?}");
    restart(cx, handle, &view);
    assert_eq!(phase(cx, &view), Some(READY), "a double press is no answer");
    assert_eq!(held(cx, &view), Some((Some(1), "Codex".to_string(), WORDS.to_string())), "and the words are kept");
    time_goes_by(cx, &view, Duration::from_secs(1));
    restart(cx, handle, &view);
    assert_eq!(phase(cx, &view), Some(Phase::Leaving), "the press after the time to read it begins the restart");
    assert!(asked(cx, &view).is_empty(), "and the question is not left standing: {:?}", asked(cx, &view));
    // The folders of the test hold no build: the step stops and says why, which shows that it began.
    settle(cx, handle);
    assert!(matches!(phase(cx, &view), Some(Phase::Failed(_))), "{:?}", phase(cx, &view));
}

/// A press that is not the answer, one that comes after the question lapsed, and one that finds other words, begin nothing: the restart waits for an explicit yes to the words that were read.
#[gpui_kit::test]
fn a_press_that_is_not_the_answer_begins_no_restart_and_leaves_the_words_for_the_same_thread(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, "call-cancel", "install_updates = false\n", Some(READY), true);
    hold(cx, &view, Some(WORDS));
    let before = held(cx, &view);
    restart(cx, handle, &view);
    // The question was left, and it lapsed: the press after that is a question again and never a yes.
    time_goes_by(cx, &view, Duration::from_secs(7));
    restart(cx, handle, &view);
    assert_eq!(phase(cx, &view), Some(READY), "a question that was left is asked again");
    assert!(asked(cx, &view).len() == 1 && asked(cx, &view)[0].contains("Codex"), "one question stands: {:?}", asked(cx, &view));
    assert_eq!(held(cx, &view), before, "the same words, for the same Thread");
    // The person goes on writing before they press again: the yes would be for words that nobody read.
    time_goes_by(cx, &view, Duration::from_secs(1));
    hold(cx, &view, Some("fix the parser and the lexer"));
    restart(cx, handle, &view);
    assert_eq!(phase(cx, &view), Some(READY), "it asks about the words that are there now");
    assert_eq!(held(cx, &view).map(|(_, _, words)| words).as_deref(), Some("fix the parser and the lexer"), "and nothing of what was written is lost");
    settle(cx, handle);
    assert_eq!(phase(cx, &view), Some(READY), "nothing began");
}

/// The words of a call that is in the window of another computer or of an agent have no pane here, and the restart asks about them all the same.
#[gpui_kit::test]
fn a_call_in_another_window_of_the_app_is_asked_about_by_the_restart_too(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, "call-elsewhere", "install_updates = false\n", Some(READY), true);
    cx.update(|cx| view.update(cx, |ws, _| ws.voice_hold_unsent(None, "Codex", Some(WORDS))));
    restart(cx, handle, &view);
    assert_eq!(phase(cx, &view), Some(READY), "the first press asks and begins nothing");
    assert!(asked(cx, &view).len() == 1 && asked(cx, &view)[0].contains("Codex"), "{:?}", asked(cx, &view));
    time_goes_by(cx, &view, Duration::from_secs(1));
    restart(cx, handle, &view);
    assert_eq!(phase(cx, &view), Some(Phase::Leaving), "the press after the time to read it begins the restart");
    settle(cx, handle);
}

/// The text that was changed and the review comments are asked about first, and each yes is asked for once: the words of the call come last, and a press that leaves them unanswered has dropped
/// nothing of the call.
#[gpui_kit::test]
fn the_words_of_a_call_are_asked_about_after_the_review_comments_and_each_yes_is_asked_for_once(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, "call-order", "install_updates = false\n", Some(READY), true);
    review(cx, &view, 2, 1);
    hold(cx, &view, Some(WORDS));
    restart(cx, handle, &view);
    let said = asked(cx, &view);
    assert!(said.len() == 1 && said[0].contains("2 comments"), "the comments are asked about first: {said:?}");
    time_goes_by(cx, &view, Duration::from_secs(1));
    restart(cx, handle, &view);
    assert_eq!(phase(cx, &view), Some(READY), "the yes to the comments begins nothing: the words of the call are asked about next");
    let said = asked(cx, &view);
    assert!(said.len() == 1 && said[0].contains("Codex"), "{said:?}");
    assert_eq!(held(cx, &view), Some((Some(1), "Codex".to_string(), WORDS.to_string())), "and the call still holds them");
    time_goes_by(cx, &view, Duration::from_secs(1));
    restart(cx, handle, &view);
    assert_eq!(phase(cx, &view), Some(Phase::Leaving), "the comments are not asked about again, and the yes to the words begins the restart");
    settle(cx, handle);
}

#[gpui_kit::test]
fn a_press_on_restart_asks_nothing_where_the_call_holds_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, "call-none", "install_updates = false\n", Some(READY), true);
    hold(cx, &view, None);
    restart(cx, handle, &view);
    assert_eq!(phase(cx, &view), Some(Phase::Leaving), "the first press begins the restart");
    assert!(asked(cx, &view).is_empty(), "no question stands: {:?}", asked(cx, &view));
    settle(cx, handle);
}
