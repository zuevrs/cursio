//! The way into `Update when idle` on the card (`update_notice.rs`) for what only the windows hold (`Held`): a program that runs in a Terminal of a window that holds its panes itself, text that was changed in
//! a file and not saved, and the words that a dictation kept, with no agent at work. `Restart to update` would ask about them first (or let them go), so the card offers the wait instead; a press on it
//! waits and says what for, `Cancel` lets the wait go, and the start goes on by itself once nothing holds it, reading what the windows hold again at every look. The windows are GPUI's test platform on
//! folders of the test's own with no zip and no build in them, as in `wait_tests`: a step that is begun stops at once and says why, which is how a test sees that it began. A test's window is no one's
//! own, so a test that needs one says so (`OwnRun`): that changes only what a restart ends there, and nothing of a person's is touched.

use super::impact::OwnRun;
use super::*;
use crate::workspace::popover_kit::click;
use crate::workspace::update_auto_window_tests::{open, phase, settle};
use crate::workspace::update_card_tests::{boxes, drawn};
use gpui_kit::{AnyWindowHandle, Entity, TestAppContext};

const READY: Phase = Phase::Ready(Language::Same);

/// The buttons of the card, by the names that a script clicks them by.
const LATER: &str = "update-card-later";
const CANCEL: &str = "update-card-cancel";
const IDLE: &str = "update-card-idle";
const UPDATE: &str = "update-card-update";

/// A program runs in front of the shell of the Terminal in the pane `1` that `open` makes, or (a shell's name) the one that ran is over.
fn runs(cx: &mut TestAppContext, view: &Entity<Workspace>, process: &str) {
    cx.update(|cx| view.update(cx, |ws, cx| ws.panes[&1].terminal.clone().update(cx, |terminal, cx| terminal.process_is(process, cx))));
}

/// The wait that the window looks again after, and what a look that begins the restart starts.
fn tick(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    cx.executor().advance_clock(Duration::from_secs(3));
    settle(cx, handle);
}

/// Which buttons of the card the last frame drew, in the order of `LATER`, `CANCEL`, `IDLE`, `UPDATE`.
fn card(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Vec<&'static str> {
    let all = boxes(cx, handle);
    [LATER, CANCEL, IDLE, UPDATE].into_iter().filter(|name| drawn(&all, name)).collect()
}

/// Whether the card asked a question of the person.
fn asked(cx: &mut TestAppContext, view: &Entity<Workspace>) -> bool {
    cx.update(|cx| view.read(cx).update.inside.as_ref().is_some_and(|inside| inside.asked.is_some()))
}

/// Whether the wait is on.
fn armed(cx: &mut TestAppContext, view: &Entity<Workspace>) -> bool {
    cx.update(|cx| view.read(cx).update.when_idle.is_some())
}

/// What the card says it waits for now.
fn says(cx: &mut TestAppContext, view: &Entity<Workspace>) -> &'static str {
    cx.update(|cx| {
        let ws = view.read(cx);
        ws.update_wait_words(ws.update_agents_busy(cx), cx)
    })
}

/// A text of `notes.txt` that was changed from `one` to `words` and not saved is put away in the window.
fn change(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, words: &str) {
    handle.update(cx, |_, window, cx| view.update(cx, |ws, cx| ws.unsaved_text_on_a_base_for_test(std::path::Path::new("notes.txt"), "one\n", words, window, cx))).expect("the window is open");
}

/// The words of that text are written over by `words`, as the input method does.
fn write_over(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, words: &str) {
    handle.update(cx, |_, window, cx| view.update(cx, |ws, cx| ws.type_over_unsaved_text_for_test(std::path::Path::new("notes.txt"), words, window, cx))).expect("the window is open");
}

/// A program that the restart would end holds the start although no agent does: the card offers to wait for it, beside the two buttons that stay, and takes the offer back when the program is over.
/// Where nothing runs there is nothing to wait for, and `Restart to update` is the same thing.
#[gpui_kit::test]
fn a_program_in_a_terminal_that_the_restart_would_end_is_offered_the_wait_and_the_offer_goes_when_it_is_over(cx: &mut TestAppContext) {
    let _own = OwnRun::begins();
    let (_guard, handle, view) = open(cx, "idle-card-program", "install_updates = false\n", Some(READY), true);
    assert_eq!(card(cx, handle), [LATER, UPDATE], "nothing holds the start, so there is nothing to wait for");
    runs(cx, &view, "sleep");
    assert!(cx.update(|cx| view.read(cx).update_agents_busy(cx).idle()), "no agent holds the start: the program is all that does");
    assert_eq!(card(cx, handle), [LATER, IDLE, UPDATE], "the restart would end the program, and no agent holds it: the wait is offered");
    runs(cx, &view, "zsh");
    assert_eq!(card(cx, handle), [LATER, UPDATE], "the program is over: nothing is left to wait for");
    // A login on another computer is a program of the Terminal as well, and the restart would end it: it holds the start in the same way.
    runs(cx, &view, "ssh");
    assert_eq!(card(cx, handle), [LATER, IDLE, UPDATE], "a login on another computer is waited for as a program is");
    runs(cx, &view, "zsh");
    assert_eq!(card(cx, handle), [LATER, UPDATE], "the login is over: nothing is left to wait for");
}

/// Where a server holds the panes (a test's window is no one's own) a program of them stays with the server when the window restarts: nothing is cut, so nothing is waited for, and the card
/// does not offer a wait that `Restart to update` would not have.
#[gpui_kit::test]
fn a_program_in_a_terminal_that_a_server_keeps_is_not_waited_for_and_the_card_offers_no_wait(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, "idle-card-server", "install_updates = false\n", Some(READY), true);
    runs(cx, &view, "sleep");
    assert!(!cx.update(|cx| view.read(cx).update_held(cx).any()), "the restart ends no program of the panes of a server, and nothing else is held");
    assert_eq!(card(cx, handle), [LATER, UPDATE], "the plain button is all that the card has");
}

/// Each thing that only the windows hold makes the card offer the wait, and the offer goes with it: a text that was changed and not saved, and the words that a dictation kept. Review comments that no
/// prompt has taken and the words of a call that were not sent were offered before (an agent's start waits for them as well, `Busy`) and stay so.
#[gpui_kit::test]
fn the_card_offers_the_wait_for_each_thing_the_windows_hold_and_takes_it_back_when_it_is_let_go(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, "idle-card-each", "install_updates = false\n", Some(READY), true);
    assert_eq!(card(cx, handle), [LATER, UPDATE], "nothing is held");
    change(cx, handle, &view, "two\n");
    assert_eq!(card(cx, handle), [LATER, IDLE, UPDATE], "text that was changed in a file and not saved");
    cx.update(|cx| view.update(cx, |ws, cx| ws.texts_given_up(cx)));
    assert_eq!(card(cx, handle), [LATER, UPDATE], "the text is let go");
    assert!(cx.update(|cx| view.update(cx, |ws, cx| ws.keep_screen_words(1, "git status", cx))), "the pane keeps the words");
    assert_eq!(card(cx, handle), [LATER, IDLE, UPDATE], "words that a dictation kept");
    assert!(cx.update(|cx| view.update(cx, |ws, cx| ws.dismiss_screen_words_for_test(1, cx))), "there were words to let go of");
    assert_eq!(card(cx, handle), [LATER, UPDATE], "the words are let go");
    cx.update(|cx| view.update(cx, |ws, _| ws.review_for_test(std::path::PathBuf::from("/some/project"), 1, 0)));
    assert_eq!(card(cx, handle), [LATER, IDLE, UPDATE], "a review comment that no prompt has taken");
    cx.update(|cx| view.update(cx, |ws, _| ws.files.card.review = None));
    assert_eq!(card(cx, handle), [LATER, UPDATE], "the comment is put away");
    cx.update(|cx| view.update(cx, |ws, _| ws.voice_hold_unsent(Some(1), "Codex", Some("fix the parser"))));
    assert_eq!(card(cx, handle), [LATER, IDLE, UPDATE], "words of a call that were not sent");
    cx.update(|cx| view.update(cx, |ws, _| ws.voice_hold_unsent(Some(1), "Codex", None)));
    assert_eq!(card(cx, handle), [LATER, UPDATE], "the call has nothing unsent");
}

/// The way that a person meets it: with only a Terminal program in the way, the press waits, the card says what for and has `Cancel` where `Later` was, and `Cancel` lets the wait go: the card has its
/// buttons again (the wait is offered again, since the program still runs), and when the program is over later nothing is started, because nothing waits.
#[gpui_kit::test]
fn a_wait_asked_for_a_program_says_so_and_cancel_lets_it_go_while_the_program_still_runs(cx: &mut TestAppContext) {
    let _own = OwnRun::begins();
    let (_guard, handle, view) = open(cx, "idle-card-cancel", "install_updates = false\n", Some(READY), true);
    runs(cx, &view, "sleep");
    assert_eq!(card(cx, handle), [LATER, IDLE, UPDATE], "the wait is offered for the program");
    click(cx, handle, "", IDLE);
    assert_eq!(phase(cx, &view), Some(READY), "the program still runs: nothing is started");
    assert!(armed(cx, &view), "the window looks again for the end of it");
    assert_eq!(says(cx, &view), tr!(WAIT_PROGRAMS), "the card says it waits for the program");
    assert_eq!(card(cx, handle), [CANCEL, UPDATE], "`Cancel` is where `Later` was, the wait is not offered twice, and `Restart to update` stays as the person's word to go now");
    tick(cx, handle);
    assert!(armed(cx, &view) && !asked(cx, &view), "a look that nobody pressed for asks nothing, and the wait goes on");
    click(cx, handle, "", CANCEL);
    assert!(!armed(cx, &view), "the wait is let go of");
    assert_eq!(phase(cx, &view), Some(READY), "nothing was started");
    assert_eq!(card(cx, handle), [LATER, IDLE, UPDATE], "the card has its buttons again, and the program is still there to wait for");
    runs(cx, &view, "zsh");
    for look in 1..=2 {
        tick(cx, handle);
        assert_eq!(phase(cx, &view), Some(READY), "look {look}: the program is over, and nothing is started, because nothing waits");
        assert!(!armed(cx, &view), "look {look}: no look is kept");
    }
    assert_eq!(card(cx, handle), [LATER, UPDATE], "the program is over: nothing is left to wait for");
}

/// The wait that was pressed on the card goes through every look with the program there, asks nothing on the way, and begins the restart at the first look after the program is over. A step that stops
/// (these folders have no build) leaves the card at its buttons, with the one that tries again, and no wait.
#[gpui_kit::test]
fn a_wait_asked_for_a_program_begins_the_restart_once_it_is_over_without_a_question(cx: &mut TestAppContext) {
    let _own = OwnRun::begins();
    let (_guard, handle, view) = open(cx, "idle-card-release", "install_updates = false\n", Some(READY), true);
    runs(cx, &view, "sleep");
    click(cx, handle, "", IDLE);
    for look in 1..=3 {
        tick(cx, handle);
        assert_eq!(phase(cx, &view), Some(READY), "look {look}: the program still runs, and the build still waits");
        assert!(armed(cx, &view), "look {look}: the wait goes on");
        assert!(!asked(cx, &view), "look {look}: nobody pressed `Restart to update`, so nothing is asked");
        assert_eq!(says(cx, &view), tr!(WAIT_PROGRAMS), "look {look}: and the card still says what it waits for");
    }
    // The program is over: nothing holds the start back, and the next look begins it.
    runs(cx, &view, "zsh");
    assert_eq!(says(cx, &view), tr!(WAIT_NEXT), "nothing is held, so the card says the restart is next");
    tick(cx, handle);
    // The folders of the test hold no build: the step stops and says why, which shows that it began.
    assert!(matches!(phase(cx, &view), Some(Phase::Failed(_))), "the program is over: the restart began ({:?})", phase(cx, &view));
    assert!(!asked(cx, &view), "it began without a question");
    assert!(!armed(cx, &view), "a step that stopped is the person's to press again, so nothing looks any more");
    assert_eq!(card(cx, handle), [LATER, UPDATE], "the card is at its buttons, the second one to try again, and no wait is offered for what no longer holds");
}

/// The wait reads what the windows hold again at every look, so the latest words of a text are what it waits for: words that are written over still hold the start, and words that are brought back to
/// what the file holds are no loss, so the next look begins the restart. A text alone is enough to be offered the wait, in a window that is no one's own.
#[gpui_kit::test]
fn the_wait_goes_by_the_latest_words_of_a_text_that_was_changed_and_not_saved(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, "idle-card-latest", "install_updates = false\n", Some(READY), true);
    change(cx, handle, &view, "two\n");
    assert_eq!(card(cx, handle), [LATER, IDLE, UPDATE], "a text that is changed and not saved");
    click(cx, handle, "", IDLE);
    assert!(armed(cx, &view) && phase(cx, &view) == Some(READY), "the start waits for the text");
    assert_eq!(says(cx, &view), tr!(WAIT_TEXTS), "the card says it waits for the text");
    write_over(cx, handle, &view, "six\n");
    tick(cx, handle);
    assert_eq!(phase(cx, &view), Some(READY), "the latest words are not saved either, so the start still waits");
    assert!(armed(cx, &view) && !asked(cx, &view), "and it asks nothing: the person is not at the window to say that they may go");
    assert_eq!(says(cx, &view), tr!(WAIT_TEXTS), "the card still names the text");
    write_over(cx, handle, &view, "one\n");
    assert_eq!(says(cx, &view), tr!(WAIT_NEXT), "the words are what the file holds: nothing is changed, and the restart is next");
    tick(cx, handle);
    assert!(matches!(phase(cx, &view), Some(Phase::Failed(_))), "the text is no loss any more: the restart began ({:?})", phase(cx, &view));
    assert!(!armed(cx, &view), "a step that stopped is the person's to press again");
}

/// A text that comes while a program is waited for holds the start as well, and the card names it first: the program that the wait was asked for may be over and the start still waits, until
/// the text is saved or let go. What came after the wait began is read at the next look, and none of it is cut unasked.
#[gpui_kit::test]
fn a_text_that_comes_while_a_program_is_waited_for_holds_the_start_after_the_program_is_over(cx: &mut TestAppContext) {
    let _own = OwnRun::begins();
    let (_guard, handle, view) = open(cx, "idle-card-came-after", "install_updates = false\n", Some(READY), true);
    runs(cx, &view, "sleep");
    click(cx, handle, "", IDLE);
    assert_eq!(says(cx, &view), tr!(WAIT_PROGRAMS), "the wait is for the program");
    change(cx, handle, &view, "two\n");
    assert_eq!(says(cx, &view), tr!(WAIT_TEXTS), "a text came: it is said before the program");
    runs(cx, &view, "zsh");
    for look in 1..=2 {
        tick(cx, handle);
        assert_eq!(phase(cx, &view), Some(READY), "look {look}: the program is over, and the text that came after the wait began still holds the start");
        assert!(armed(cx, &view) && !asked(cx, &view), "look {look}: the wait goes on and asks nothing");
        assert_eq!(says(cx, &view), tr!(WAIT_TEXTS), "look {look}: the card names the text");
    }
    cx.update(|cx| view.update(cx, |ws, cx| ws.texts_given_up(cx)));
    assert_eq!(says(cx, &view), tr!(WAIT_NEXT), "the text is let go: nothing is held, and the restart is next");
    tick(cx, handle);
    assert!(matches!(phase(cx, &view), Some(Phase::Failed(_))), "nothing holds the start: the restart began ({:?})", phase(cx, &view));
}

/// The ordinary way stays: a press on `Restart to update` while a program would end asks first and starts nothing, and the card that asked offers the wait beside its answer. Choosing the wait is not
/// the yes: the question stands, and the restart that begins at the first look after the program is over is the wait's own and asks nothing.
#[gpui_kit::test]
fn a_card_that_asked_about_a_program_offers_the_wait_beside_its_answer_and_waiting_is_not_the_yes(cx: &mut TestAppContext) {
    let _own = OwnRun::begins();
    let (_guard, handle, view) = open(cx, "idle-card-asked", "install_updates = false\n", Some(READY), true);
    runs(cx, &view, "sleep");
    click(cx, handle, "", UPDATE);
    assert_eq!(phase(cx, &view), Some(READY), "the program would end with the restart, so the card asked and nothing began");
    assert!(asked(cx, &view), "the card asked about the program");
    assert_eq!(card(cx, handle), [LATER, IDLE, UPDATE], "the person who is asked may wait instead of answering");
    click(cx, handle, "", IDLE);
    assert!(armed(cx, &view) && phase(cx, &view) == Some(READY), "the wait is on, and nothing began");
    assert!(asked(cx, &view), "waiting is not the yes: the question stands");
    assert_eq!(says(cx, &view), tr!(WAIT_PROGRAMS), "the card says it waits for the program");
    tick(cx, handle);
    assert_eq!(phase(cx, &view), Some(READY), "the program still runs: the look that nobody pressed for does not answer the question");
    runs(cx, &view, "zsh");
    tick(cx, handle);
    assert!(matches!(phase(cx, &view), Some(Phase::Failed(_))), "the program is over: the wait began the restart ({:?})", phase(cx, &view));
    assert!(!armed(cx, &view), "a step that stopped is the person's to press again");
}
