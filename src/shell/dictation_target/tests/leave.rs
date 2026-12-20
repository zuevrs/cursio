//! The end of the window while the words of a talk wait for the person to put in or let go of (`Shell::kept_words_wait`, `Workspace::ask_before_dropping_kept_words`). The words are the real ones,
//! kept the way a late talk keeps them: it began in a pane, the keyboard went elsewhere, and the recognizer's last words came after, so they wait over the field of the Thread or over the screen of the
//! program that the talk began in, in the memory of the window and nowhere else. Quit, Quit and End All Panes and the close of the window ask first, as they do for text that was changed and not saved
//! and for the message of a call that was not sent: the first press says how many panes keep words and the end waits, the same press again, after the time to read it, goes on. A press that is not the
//! answer (a double click, one that comes after the question lapsed, one that finds other words) changes nothing: every word stays where it was, still offered for `Insert` and `Dismiss`, and nothing is
//! put in a field, typed in a program or sent. The microphone is a stand-in and no agent runs.

use super::*;
use crate::workspace::Workspace;
use std::time::Duration;

/// What Quit asks before it ends anything, once: whether a question was put and the end waits for the press that answers it.
fn quit_asks_now(cx: &mut TestAppContext, o: &Opened) -> bool {
    o.handle.update(cx, |_, window, cx| o.shell.update(cx, |shell, cx| shell.quit_asks(window, cx))).expect("the window is open")
}

/// `Quit and End All Panes` is pressed once, as its own key does.
fn quit_and_end_is_pressed(cx: &mut TestAppContext, o: &Opened) {
    o.handle.update(cx, |_, window, cx| o.shell.update(cx, |shell, cx| shell.quit_and_end(EndAsked::ByCommand, window, cx))).expect("the window is open");
}

/// The window is told to close, as its red button does: whether it closes.
fn closes(cx: &mut TestAppContext, o: &Opened) -> bool {
    o.handle.update(cx, |_, window, cx| o.shell.update(cx, |shell, cx| shell.closing(window, cx))).expect("the window is open")
}

/// What `Quit and End All Panes` asks one after the other (`Shell::quit_and_end`) without the end that follows the last of them: whether it waits.
fn the_end_asks(cx: &mut TestAppContext, o: &Opened) -> bool {
    o.shell.update(cx, |shell, cx| shell.kept_words_wait(cx) || shell.asks_before_ending(EndAsked::ByCommand, cx))
}

/// A talk that began in `pane` and whose last words came after the keyboard went to `away`: the pane keeps `words`, over its field or over its program's screen.
fn a_late_talk(cx: &mut TestAppContext, o: &Opened, pane: PaneId, away: PaneId, words: &str) {
    go_to(cx, o, pane);
    begin_a_talk(cx, o, words);
    stop_listening(cx, o);
    go_to(cx, o, away);
    hears(cx, o, Heard::Said(words.to_string()));
}

/// What the shell `pane` keeps over its program's screen.
fn on_the_screen(cx: &mut TestAppContext, o: &Opened, pane: PaneId) -> Option<String> {
    o.shell.read_with(cx, |shell, cx| shell.local().read(cx).screen_words_for_test(pane))
}

/// The time to read what was asked goes by (and a longer one lets it lapse).
fn time_goes_by(cx: &mut TestAppContext, o: &Opened, by: Duration) {
    o.shell.update(cx, |shell, cx| shell.local().update(cx, |workspace, _| workspace.age_quit_confirm_for_test(by)));
}

/// Every note that a pane of the window says: what stands asked.
fn asked(cx: &mut TestAppContext, o: &Opened) -> Vec<String> {
    o.shell.read_with(cx, |shell, cx| shell.local().read(cx).notes_for_test())
}

/// The question about the words that a talk kept stands.
fn kept_is_asked(cx: &mut TestAppContext, o: &Opened) -> bool {
    let notes = asked(cx, o);
    (1..=4).any(|panes| notes.iter().any(|note| note.contains(&Workspace::kept_words_question_for_test(panes))))
}

/// `Insert` of the Thread `THREAD`, as its button does it.
fn put_in(cx: &mut TestAppContext, o: &Opened) {
    ask(cx, o, |shell, window, cx| {
        let chat = shell.local().read(cx).voice_chat_to_stop(THREAD).expect("a Thread");
        chat.update(cx, |chat, cx| chat.insert_kept_dictation(window, cx));
    });
}

/// `Dismiss` of the Thread `THREAD`, as its cross does it.
fn let_go(cx: &mut TestAppContext, o: &Opened) {
    ask(cx, o, |shell, _, cx| {
        let chat = shell.local().read(cx).voice_chat_to_stop(THREAD).expect("a Thread");
        chat.update(cx, |chat, cx| chat.dismiss_kept_dictation(cx));
    });
}

/// A Thread that works, in a pane of the window's own: what the question of `Quit and End All Panes` counts.
fn a_session_works(cx: &mut TestAppContext, o: &Opened) {
    ask(cx, o, |shell, window, cx| {
        let hello = Event::Hello { who: "Claude Code".into(), cwd: "/tmp".into(), ready: true, session: None };
        let events = [Event::Reset, hello, Event::Started];
        shell.local().update(cx, |workspace, cx| workspace.thread_for_test(9983, &events, window, cx));
    });
}

#[gpui_kit::test]
fn quit_asks_before_it_lets_go_of_the_words_a_talk_kept_and_the_thread_keeps_exactly_those(cx: &mut TestAppContext) {
    let _store = no_accounts("shell-dictation-leave-quit");
    let o = scene(cx);
    a_late_talk(cx, &o, THREAD, SHELL, "fix the login");
    assert_eq!(kept_in(cx, &o, THREAD).as_deref(), Some("fix the login"), "the words are kept in the Thread they were said in");
    let before = sent(cx, &o);
    assert!(quit_asks_now(cx, &o), "the first press asks, and the end waits");
    assert!(kept_is_asked(cx, &o), "{:?}", asked(cx, &o));
    assert_eq!(kept_in(cx, &o, THREAD).as_deref(), Some("fix the login"), "the Thread still keeps exactly those words");
    assert_eq!(draft_of(cx, &o, THREAD), "", "none of them was put in its field");
    assert_eq!(sent(cx, &o), before, "and none was typed or sent");
    time_goes_by(cx, &o, Duration::from_secs(1));
    assert!(!quit_asks_now(cx, &o), "the press after the time to read it is the answer: the quit goes on");
    assert!(!kept_is_asked(cx, &o), "and no question is left standing: {:?}", asked(cx, &o));
}

#[gpui_kit::test]
fn quit_and_end_all_panes_asks_the_same_question_and_so_does_a_quit_before_the_answer(cx: &mut TestAppContext) {
    let _store = no_accounts("shell-dictation-leave-end");
    let o = scene(cx);
    a_late_talk(cx, &o, THREAD, SHELL, "fix the login");
    quit_and_end_is_pressed(cx, &o);
    assert!(kept_is_asked(cx, &o), "Quit and End All Panes asks as Quit does: {:?}", asked(cx, &o));
    assert_eq!(kept_in(cx, &o, THREAD).as_deref(), Some("fix the login"), "and the end waits");
    // Quit a moment after it is a second press of the same gesture and no answer: it asks about the same words.
    assert!(quit_asks_now(cx, &o), "the end still waits");
    assert_eq!(kept_in(cx, &o, THREAD).as_deref(), Some("fix the login"), "with the same words");
}

#[gpui_kit::test]
fn a_press_that_is_not_the_answer_asks_again_and_every_word_stays_exactly_as_it_was(cx: &mut TestAppContext) {
    let _store = no_accounts("shell-dictation-leave-cancel");
    let o = scene(cx);
    a_late_talk(cx, &o, THREAD, SHELL, "fix the login");
    let before = sent(cx, &o);
    assert!(!closes(cx, &o), "the first press asks, and the window stays");
    assert!(!closes(cx, &o), "a double press is no answer");
    // The question was left, and it lapsed: the press after that is a question again and never a yes.
    time_goes_by(cx, &o, Duration::from_secs(7));
    assert!(!closes(cx, &o), "a question that was left is asked again");
    assert!(kept_is_asked(cx, &o), "{:?}", asked(cx, &o));
    assert_eq!(kept_in(cx, &o, THREAD).as_deref(), Some("fix the login"), "the same words, still offered");
    assert_eq!(draft_of(cx, &o, THREAD), "", "none of them was put in the field");
    assert_eq!(sent(cx, &o), before, "and none of them was typed or sent");
    // The retry goes once: the press after the time to read the new question is its answer.
    time_goes_by(cx, &o, Duration::from_secs(1));
    assert!(closes(cx, &o), "asked once more, and answered once");
    assert!(!kept_is_asked(cx, &o), "{:?}", asked(cx, &o));
}

#[gpui_kit::test]
fn words_that_a_late_talk_adds_after_the_question_are_asked_about_anew(cx: &mut TestAppContext) {
    let _store = no_accounts("shell-dictation-leave-late");
    let o = scene(cx);
    a_late_talk(cx, &o, THREAD, SHELL, "fix the login");
    assert!(!closes(cx, &o), "the first press asks");
    time_goes_by(cx, &o, Duration::from_secs(1));
    // The last words of another talk come before the press that would have been the answer: nobody has read them, and the keyboard is elsewhere still.
    a_late_talk(cx, &o, THREAD, SHELL, "and run it");
    assert_eq!(kept_in(cx, &o, THREAD).as_deref(), Some("fix the login and run it"), "the second phrase is added to the first, and nothing that was said is lost");
    assert!(!closes(cx, &o), "it asks about the words that are there now");
    assert!(kept_is_asked(cx, &o), "{:?}", asked(cx, &o));
    time_goes_by(cx, &o, Duration::from_secs(1));
    assert!(closes(cx, &o), "the press after the time to read the new question is its answer");
}

#[gpui_kit::test]
fn words_kept_over_the_screen_of_a_shell_are_asked_about_by_quit_too(cx: &mut TestAppContext) {
    let _store = no_accounts("shell-dictation-leave-screen");
    let o = scene(cx);
    a_late_talk(cx, &o, SHELL, THREAD, "git status");
    assert_eq!(on_the_screen(cx, &o, SHELL).as_deref(), Some("git status"), "the shell keeps them over its screen");
    assert!(quit_asks_now(cx, &o), "the first press asks, and the end waits");
    assert!(kept_is_asked(cx, &o), "{:?}", asked(cx, &o));
    assert_eq!(on_the_screen(cx, &o, SHELL).as_deref(), Some("git status"), "and the shell still keeps exactly those words");
    time_goes_by(cx, &o, Duration::from_secs(1));
    assert!(!quit_asks_now(cx, &o), "the press after the time to read it is the answer");
}

#[gpui_kit::test]
fn the_words_of_two_panes_are_one_question_and_one_press_after_the_reading_answers_it_for_both(cx: &mut TestAppContext) {
    let _store = no_accounts("shell-dictation-leave-two");
    let o = scene(cx);
    a_late_talk(cx, &o, THREAD, SHELL, "fix the login");
    a_late_talk(cx, &o, SHELL, THREAD, "git status");
    assert!(!closes(cx, &o), "the first press asks");
    let two = Workspace::kept_words_question_for_test(2);
    assert!(asked(cx, &o).iter().any(|note| note.contains(&two)), "one question says how many panes keep words: {:?}", asked(cx, &o));
    time_goes_by(cx, &o, Duration::from_secs(1));
    assert!(closes(cx, &o), "and one press after the reading answers it");
}

#[gpui_kit::test]
fn the_yes_to_the_words_is_not_asked_for_again_by_the_next_question_of_the_same_end(cx: &mut TestAppContext) {
    let _store = no_accounts("shell-dictation-leave-sessions");
    let o = scene(cx);
    a_late_talk(cx, &o, THREAD, SHELL, "fix the login");
    a_session_works(cx, &o);
    assert!(the_end_asks(cx, &o), "the words are asked about first");
    assert!(kept_is_asked(cx, &o), "{:?}", asked(cx, &o));
    time_goes_by(cx, &o, Duration::from_secs(1));
    assert!(the_end_asks(cx, &o), "its yes is taken, and the sessions that the end stops are asked about next: the end still waits");
    assert!(!kept_is_asked(cx, &o), "one question stands at a time: {:?}", asked(cx, &o));
    time_goes_by(cx, &o, Duration::from_secs(1));
    assert!(!the_end_asks(cx, &o), "the press that answers that one is the last: the words are not asked about again, for the person said yes to them");
    assert_eq!(kept_in(cx, &o, THREAD).as_deref(), Some("fix the login"), "and the questions let go of nothing themselves");
}

#[gpui_kit::test]
fn a_window_that_is_only_put_away_asks_nothing_and_lets_go_of_nothing(cx: &mut TestAppContext) {
    let _store = no_accounts("shell-dictation-leave-resident");
    let o = scene(cx);
    a_late_talk(cx, &o, THREAD, SHELL, "fix the login");
    o.shell.update(cx, |shell, _| shell.resident = true);
    assert!(!closes(cx, &o), "a window that is always at hand is only put away: it does not close");
    assert!(!kept_is_asked(cx, &o), "and it asks nothing: {:?}", asked(cx, &o));
    assert_eq!(kept_in(cx, &o, THREAD).as_deref(), Some("fix the login"), "the words are as they were");
}

#[gpui_kit::test]
fn nothing_is_asked_where_nothing_is_lost(cx: &mut TestAppContext) {
    let _store = no_accounts("shell-dictation-leave-none");
    let o = scene(cx);
    assert!(closes(cx, &o), "a window that keeps no words closes at once");
    // The words are put in: they are in the field, and the Thread keeps none to lose.
    a_late_talk(cx, &o, THREAD, SHELL, "fix the login");
    put_in(cx, &o);
    assert_eq!(kept_in(cx, &o, THREAD), None, "nothing is kept over the field once they are in it");
    assert!(draft_of(cx, &o, THREAD).contains("fix the login"), "they are in the field: {:?}", draft_of(cx, &o, THREAD));
    assert!(closes(cx, &o), "so nothing is asked");
    // The words are let go of by the person's own cross: that is their answer.
    a_late_talk(cx, &o, THREAD, SHELL, "and run it");
    let_go(cx, &o);
    assert!(closes(cx, &o), "words that were let go of are no loss");
    assert!(!kept_is_asked(cx, &o), "no question stands: {:?}", asked(cx, &o));
}

#[gpui_kit::test]
fn a_pane_that_was_closed_takes_its_words_with_it_and_the_end_asks_about_nothing(cx: &mut TestAppContext) {
    let _store = no_accounts("shell-dictation-leave-closed");
    let o = scene(cx);
    a_late_talk(cx, &o, THREAD, SHELL, "fix the login");
    ask(cx, &o, |shell, window, cx| shell.local().update(cx, |workspace, cx| workspace.close_pane_of_test(THREAD, window, cx)));
    assert!(closes(cx, &o), "the words went with their pane, which is what the press that closed it said yes to");
    assert!(!kept_is_asked(cx, &o), "no question stands: {:?}", asked(cx, &o));
}
