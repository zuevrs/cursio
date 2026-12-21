//! What the card says while `Update when idle` waits (`wait_words_held`): text that was changed in a file and not saved, the words that a dictation kept, and, in a window that holds its panes itself, a
//! program that runs in a Terminal, are held by the windows alone and hold the start back as an agent at work does, so the card names them instead of the quiet, after what the agents, the review
//! comments and a call hold. The windows are GPUI's test platform on folders of the test's own with no zip and no build in them, as in `update_kept_tests`: a step that is begun stops at once and says
//! why, so each wait here begins with something that holds it. A test's window is no one's own, so a test that needs one says so (`OwnRun`): that changes only what a restart ends there, and nothing
//! of a person's is touched.

use super::impact::OwnRun;
use super::*;
use crate::workspace::update_auto_window_tests::{open, phase, settle};
use gpui_kit::{AnyWindowHandle, Entity, TestAppContext};

const READY: Phase = Phase::Ready(Language::Same);

/// A program runs in front of the shell of the Terminal in the pane `1` that `open` makes, or (a shell's name) the one that ran is over.
fn runs(cx: &mut TestAppContext, view: &Entity<Workspace>, process: &str) {
    cx.update(|cx| view.update(cx, |ws, cx| ws.panes[&1].terminal.clone().update(cx, |terminal, cx| terminal.process_is(process, cx))));
}

/// The wait that the window looks again after, and what a look that begins the restart starts.
fn tick(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    cx.executor().advance_clock(Duration::from_secs(3));
    settle(cx, handle);
}

/// Whether the card asked a question of the person (a look that nobody pressed for never does).
fn asked(cx: &mut TestAppContext, view: &Entity<Workspace>) -> bool {
    cx.update(|cx| view.read(cx).update.inside.as_ref().is_some_and(|inside| inside.asked.is_some()))
}

/// What the card says it waits for now.
fn says(cx: &mut TestAppContext, view: &Entity<Workspace>) -> &'static str {
    cx.update(|cx| {
        let ws = view.read(cx);
        ws.update_wait_words(ws.update_agents_busy(cx), cx)
    })
}

#[test]
fn the_wait_names_text_words_a_talk_kept_and_a_program_after_what_the_agents_hold_and_before_the_quiet() {
    let none = Busy::default();
    let texts = Held { texts: true, ..Held::default() };
    let kept = Held { kept: true, ..Held::default() };
    let programs = Held { programs: true, ..Held::default() };
    let both = Held { texts: true, kept: true, ..Held::default() };
    let all = Held { texts: true, kept: true, programs: true };
    let reasons = [
        (Busy { asking: true, ..none }, tr!(WAIT_ASKED)),
        (Busy { working: true, ..none }, tr!(WAIT_WORKS)),
        (Busy { unsent: true, ..none }, tr!(WAIT_COMMENTS)),
        (Busy { call: true, ..none }, tr!(WAIT_CALL)),
    ];
    for (name, quiet) in [("agents", Quiet::Agents), ("everything", Quiet::Everything)] {
        assert_eq!(wait_words_held(none, texts, quiet), tr!(WAIT_TEXTS), "{name}: text that is not saved is what it waits for");
        assert_eq!(wait_words_held(none, kept, quiet), tr!(WAIT_KEPT), "{name}: so are the words that a talk kept");
        assert_eq!(wait_words_held(none, both, quiet), tr!(WAIT_TEXTS), "{name}: the text is said before the words");
        assert_eq!(wait_words_held(none, programs, quiet), tr!(WAIT_PROGRAMS), "{name}: so is a program that runs in a Terminal, that the restart would end");
        assert_eq!(wait_words_held(none, all, quiet), tr!(WAIT_TEXTS), "{name}: the text is said before the words and the program");
        assert_eq!(wait_words_held(none, Held { kept: true, programs: true, ..Held::default() }, quiet), tr!(WAIT_KEPT), "{name}: the words are said before the program");
        assert_eq!(wait_words_held(none, Held::default(), quiet), wait_words(none, quiet), "{name}: where nothing is held it says what it always said");
        for (reason, said) in reasons {
            assert_eq!(wait_words_held(reason, all, quiet), said, "{name}: what an agent, a comment or a call holds is said before what only the windows hold");
        }
    }
    assert!(!Held::default().any() && programs.any() && texts.any() && kept.any(), "any thing that the windows hold holds the start, and nothing does not");
    let lines = [tr!(WAIT_TEXTS), tr!(WAIT_KEPT), tr!(WAIT_PROGRAMS), tr!(WAIT_QUIET), tr!(WAIT_NEXT)];
    for (at, line) in lines.iter().enumerate() {
        assert!(!line.is_empty());
        for other in &lines[..at] {
            assert_ne!(line, other, "each thing it waits for has its own line");
        }
    }
}

#[gpui_kit::test]
fn the_card_that_waits_says_when_it_is_text_that_is_not_saved_or_words_a_talk_kept_that_hold_the_start(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, "wait-says-held", "install_updates = false\n", Some(READY), true);
    handle.update(cx, |_, window, cx| view.update(cx, |ws, cx| ws.unsaved_text_for_test(std::path::Path::new("notes.txt"), window, cx))).expect("the window is open");
    cx.update(|cx| view.update(cx, |ws, cx| ws.update_restart_when_idle(cx)));
    assert_eq!(phase(cx, &view), Some(READY), "no agent is at work, and the build still waits for the text");
    assert!(cx.update(|cx| view.read(cx).update.when_idle.is_some()), "the wait is on");
    assert_eq!(says(cx, &view), tr!(WAIT_TEXTS), "the card says it waits for the text");
    // A talk kept words as well: the text is still the one that is said first.
    assert!(cx.update(|cx| view.update(cx, |ws, cx| ws.keep_screen_words(1, "git status", cx))), "the pane keeps them");
    assert_eq!(says(cx, &view), tr!(WAIT_TEXTS), "the text comes before the words");
    // The text is let go, and the words are what it waits for now.
    cx.update(|cx| view.update(cx, |ws, cx| ws.texts_given_up(cx)));
    assert_eq!(says(cx, &view), tr!(WAIT_KEPT), "the card says it waits for the words");
    // The words are dismissed: nothing holds the start back any more, and the next look begins it.
    assert!(cx.update(|cx| view.update(cx, |ws, cx| ws.dismiss_screen_words_for_test(1, cx))), "there were words to let go of");
    assert_eq!(says(cx, &view), tr!(WAIT_NEXT), "nothing is held, so the card says the restart is next");
}

#[gpui_kit::test]
fn a_window_that_holds_its_own_panes_waits_for_a_program_in_a_terminal_and_says_so_and_goes_once_it_is_over(cx: &mut TestAppContext) {
    let _own = OwnRun::begins();
    let (_guard, handle, view) = open(cx, "wait-programs", "install_updates = false\n", Some(READY), true);
    runs(cx, &view, "sleep");
    assert!(cx.update(|cx| view.read(cx).update_held(cx).programs), "the restart of this window would end the program, and no agent is at work");
    cx.update(|cx| view.update(cx, |ws, cx| ws.update_restart_when_idle(cx)));
    assert_eq!(phase(cx, &view), Some(READY), "no agent is at work, and the build still waits for the program");
    assert!(cx.update(|cx| view.read(cx).update.when_idle.is_some()), "the wait is on");
    assert_eq!(says(cx, &view), tr!(WAIT_PROGRAMS), "the card says it waits for the program");
    for look in 1..=3 {
        tick(cx, handle);
        assert_eq!(phase(cx, &view), Some(READY), "look {look}: the program still runs, and the build still waits");
        assert!(!asked(cx, &view), "look {look}: nobody pressed, so nothing is asked: the wait is not over");
        assert!(cx.update(|cx| view.read(cx).update.when_idle.is_some()), "look {look}: the wait goes on");
        assert_eq!(says(cx, &view), tr!(WAIT_PROGRAMS), "look {look}: and the card still says what it waits for");
    }
    // The program is over: nothing holds the start back, and the next look begins it.
    runs(cx, &view, "zsh");
    assert_eq!(says(cx, &view), tr!(WAIT_NEXT), "nothing is held, so the card says the restart is next");
    tick(cx, handle);
    // The folders of the test hold no build: the step stops and says why, which shows that it began.
    assert!(matches!(phase(cx, &view), Some(Phase::Failed(_))), "the program is over: the build was started ({:?})", phase(cx, &view));
}

#[gpui_kit::test]
fn the_switch_waits_for_a_program_in_a_terminal_of_a_window_that_holds_its_own_panes_through_every_look_and_asks_nothing(cx: &mut TestAppContext) {
    let _own = OwnRun::begins();
    let (_guard, handle, view) = open(cx, "wait-programs-switch", "install_updates = true\n", Some(READY), true);
    runs(cx, &view, "sleep");
    // Out of sight is when the switch goes, and nobody is at the window: the new build would end the program with no one to ask.
    cx.update(|cx| view.update(cx, |ws, cx| ws.update_auto_seen(false, cx)));
    assert_eq!(phase(cx, &view), Some(READY), "the window cannot be seen, and still the build waits for the program");
    for look in 1..=4 {
        tick(cx, handle);
        assert_eq!(phase(cx, &view), Some(READY), "look {look}: the program still runs, and the build still waits");
        assert!(!asked(cx, &view), "look {look}: nobody pressed, so nothing is asked of nobody");
    }
    runs(cx, &view, "zsh");
    tick(cx, handle);
    assert!(matches!(phase(cx, &view), Some(Phase::Failed(_))), "the program is over: the build was started ({:?})", phase(cx, &view));
}

#[gpui_kit::test]
fn a_program_in_a_terminal_holds_nothing_back_where_the_window_does_not_hold_its_own_panes(cx: &mut TestAppContext) {
    // A test's window is no one's own: its panes are the server's, and a program of them stays with the server when the window restarts.
    let (_guard, handle, view) = open(cx, "wait-programs-server", "install_updates = false\n", Some(READY), true);
    runs(cx, &view, "sleep");
    assert!(!cx.update(|cx| view.read(cx).update_held(cx).programs), "the restart ends no program of the panes of a server");
    cx.update(|cx| view.update(cx, |ws, cx| ws.update_restart_when_idle(cx)));
    tick(cx, handle);
    assert!(matches!(phase(cx, &view), Some(Phase::Failed(_))), "nothing holds the start back, so it began ({:?})", phase(cx, &view));
}
