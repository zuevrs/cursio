//! The words that a talk kept for the person to put in (over the field of a Thread, or over a program's screen: `dictation_target.rs`, `screen_words.rs`) are asked about before a way of closing their
//! pane lets them go (`dictation_leave.rs`): the cross of the pane, the cross of its tab, `Close other tabs`, `Close other panes` and the tabs that were chosen. The words are the real ones, made
//! the way a late talk makes them: it began in a pane, the keyboard went elsewhere, and the last words came after. The first press names how many panes keep words and closes nothing, the same press
//! again, after the time to read it, closes. A press that is a double click, comes after the question lapsed or finds other words is no answer, and every word stays where it was, offered for `Insert`
//! and `Dismiss`, with nothing written in a field, typed in a program or sent. The window is GPUI's test window over panes that no server knows; the programs of the panes are stand-ins and nothing
//! is heard. What Quit does is tested where the shell is (`shell/dictation_target/tests/leave.rs`) and the restart for an update in `update_kept_tests.rs`.

use super::dictation_target::Arrival;
use super::dictation_target_tests::{Scene, another_tab, arrive, begin, draft_of, everything_sent, go_to, kept_in, say, scene};
use super::limit_continue_window_tests::no_accounts;
use super::*;
use gpui_kit::TestAppContext;
use std::time::Duration;

/// Numbers that no other test gives a pane.
const BASE: PaneId = 77000;

/// A talk that began in the pane `pane` (a Thread keeps the words over its field, a shell over its screen) and whose last words came after the keyboard went to `away`: the pane keeps them.
fn keep_words(cx: &mut TestAppContext, s: &Scene, pane: PaneId, away: PaneId, talk: u64, words: &str) {
    go_to(cx, s, pane);
    let seat = begin(cx, s, talk);
    go_to(cx, s, away);
    assert_eq!(arrive(cx, s, &seat, true, &say(words)), Arrival::Kept, "the keyboard left, so the words are kept for the pane that they were said for");
}

/// What the shell `pane` keeps over its program's screen.
fn on_the_screen(cx: &mut TestAppContext, s: &Scene, pane: PaneId) -> Option<String> {
    cx.update(|cx| s.workspace.read(cx).screen_words_for_test(pane))
}

/// The cross of the pane is pressed (`repeated`: it is the second click of a double click).
fn press_pane(cx: &mut TestAppContext, s: &Scene, pane: PaneId, repeated: bool) {
    cx.update_window(s.handle, |_, window, cx| s.workspace.update(cx, |ws, cx| ws.request_close_pane(pane, repeated, window, cx))).expect("the window is open");
    cx.run_until_parked();
}

/// The cross of the tab at `ix` is pressed.
fn press_tab(cx: &mut TestAppContext, s: &Scene, ix: usize, repeated: bool) {
    cx.update_window(s.handle, |_, window, cx| s.workspace.update(cx, |ws, cx| ws.request_close_tab_with(ix, repeated, window, cx))).expect("the window is open");
    cx.run_until_parked();
}

/// `Close other tabs` of the tab at `keep_ix`.
fn press_others_of_tab(cx: &mut TestAppContext, s: &Scene, keep_ix: usize) {
    cx.update_window(s.handle, |_, window, cx| {
        s.workspace.update(cx, |ws, cx| {
            let keep = ws.tabs[keep_ix].id;
            ws.close_tabs_but(keep, false, window, cx);
        })
    })
    .expect("the window is open");
    cx.run_until_parked();
}

/// `Close other panes` of the pane `keep`.
fn press_others_of_pane(cx: &mut TestAppContext, s: &Scene, keep: PaneId) {
    cx.update_window(s.handle, |_, window, cx| s.workspace.update(cx, |ws, cx| ws.close_other_panes(keep, window, cx))).expect("the window is open");
    cx.run_until_parked();
}

/// The tabs at `a` and `b` are chosen together and their close is pressed.
fn press_chosen(cx: &mut TestAppContext, s: &Scene, a: usize, b: usize) {
    cx.update_window(s.handle, |_, window, cx| {
        s.workspace.update(cx, |ws, cx| {
            let (front, other) = (ws.tabs[a].id, ws.tabs[b].id);
            ws.chosen.toggle(other, front);
            ws.request_close_chosen(false, window, cx);
        })
    })
    .expect("the window is open");
    cx.run_until_parked();
}

/// The close of the tabs that stand chosen is pressed again.
fn press_chosen_again(cx: &mut TestAppContext, s: &Scene) {
    cx.update_window(s.handle, |_, window, cx| s.workspace.update(cx, |ws, cx| ws.request_close_chosen(false, window, cx))).expect("the window is open");
    cx.run_until_parked();
}

/// The time to read what was asked goes by (and a longer one lets it lapse).
fn time_goes_by(cx: &mut TestAppContext, s: &Scene, by: Duration) {
    cx.update(|cx| s.workspace.update(cx, |ws, _| ws.age_quit_confirm_for_test(by)));
}

/// Every note that a pane of the window says: what stands asked.
fn asked(cx: &mut TestAppContext, s: &Scene) -> Vec<String> {
    cx.update(|cx| s.workspace.read(cx).notes_for_test())
}

/// The question about the words that a talk kept stands, and says how many panes keep some.
fn kept_is_asked(cx: &mut TestAppContext, s: &Scene, panes: usize) -> bool {
    let question = Workspace::kept_words_question_for_test(panes);
    asked(cx, s).iter().any(|note| note.contains(&question))
}

/// No question about the words that a talk kept stands, whichever the count of panes that it names.
fn nothing_is_asked(cx: &mut TestAppContext, s: &Scene) -> bool {
    (1..=4).all(|panes| !kept_is_asked(cx, s, panes))
}

fn holds_pane(cx: &mut TestAppContext, s: &Scene, pane: PaneId) -> bool {
    cx.update(|cx| s.workspace.read(cx).panes.contains_key(&pane))
}

fn tabs(cx: &mut TestAppContext, s: &Scene) -> usize {
    cx.update(|cx| s.workspace.read(cx).tabs.len())
}

/// `Insert`, as its button does it.
fn put_in(cx: &mut TestAppContext, s: &Scene, thread: PaneId) {
    cx.update_window(s.handle, |_, window, cx| {
        s.workspace.update(cx, |ws, cx| {
            let chat = ws.panes[&thread].chat.clone().expect("a Thread");
            chat.update(cx, |chat, cx| chat.insert_kept_dictation(window, cx));
        })
    })
    .expect("the window is open");
    cx.run_until_parked();
}

/// `Dismiss`, as its button does it.
fn let_go(cx: &mut TestAppContext, s: &Scene, thread: PaneId) {
    cx.update(|cx| {
        s.workspace.update(cx, |ws, cx| {
            let chat = ws.panes[&thread].chat.clone().expect("a Thread");
            chat.update(cx, |chat, cx| chat.dismiss_kept_dictation(cx));
        })
    });
    cx.run_until_parked();
}

#[gpui_kit::test]
fn closing_the_pane_of_a_thread_that_keeps_dictated_words_asks_first_and_the_press_after_the_reading_closes_it(cx: &mut TestAppContext) {
    let _store = no_accounts("dictation-leave-pane");
    let s = scene(cx, BASE);
    keep_words(cx, &s, s.thread, s.shell, 1, "fix the login");
    press_pane(cx, &s, s.thread, false);
    assert!(holds_pane(cx, &s, s.thread), "nothing is closed by the first press");
    assert!(kept_is_asked(cx, &s, 1), "it says that one pane keeps words: {:?}", asked(cx, &s));
    assert_eq!(kept_in(cx, &s, s.thread).as_deref(), Some("fix the login"), "and the Thread still keeps exactly those words");
    assert_eq!(draft_of(cx, &s, s.thread), "", "nothing was written in its field");
    // The keyboard goes where the words are kept while the question stands: the words are neither put in nor let go by that, and the press that comes is still its answer.
    go_to(cx, &s, s.thread);
    assert_eq!(kept_in(cx, &s, s.thread).as_deref(), Some("fix the login"), "a change of focus takes none of them");
    time_goes_by(cx, &s, Duration::from_secs(1));
    press_pane(cx, &s, s.thread, false);
    assert!(!holds_pane(cx, &s, s.thread), "the press after the time to read it is the answer: the Thread is closed");
    assert!(nothing_is_asked(cx, &s), "and the question is not left standing: {:?}", asked(cx, &s));
}

#[gpui_kit::test]
fn a_double_click_and_a_question_that_lapsed_are_no_answer_and_every_word_stays_where_it_was(cx: &mut TestAppContext) {
    let _store = no_accounts("dictation-leave-cancel");
    let s = scene(cx, BASE + 10);
    keep_words(cx, &s, s.thread, s.shell, 1, "fix the login");
    let before = everything_sent(cx, &s, &[s.shell, s.thread]);
    press_pane(cx, &s, s.thread, false);
    time_goes_by(cx, &s, Duration::from_secs(1));
    press_pane(cx, &s, s.thread, true);
    assert!(holds_pane(cx, &s, s.thread), "the second click of a double click is no answer, however long the question has stood");
    // The question was left, and it lapsed: the press after that is a question again and never a yes.
    time_goes_by(cx, &s, Duration::from_secs(7));
    press_pane(cx, &s, s.thread, false);
    assert!(holds_pane(cx, &s, s.thread), "a question that was left is asked again");
    assert!(kept_is_asked(cx, &s, 1), "{:?}", asked(cx, &s));
    assert_eq!(kept_in(cx, &s, s.thread).as_deref(), Some("fix the login"), "the same words, still offered");
    assert_eq!(draft_of(cx, &s, s.thread), "", "none of them was put in the field");
    assert_eq!(everything_sent(cx, &s, &[s.shell, s.thread]), before, "and not a byte of them was typed, sent or kept anywhere else");
    // The retry is the same question and goes once: the press after the time to read it closes the Thread.
    time_goes_by(cx, &s, Duration::from_secs(1));
    press_pane(cx, &s, s.thread, false);
    assert!(!holds_pane(cx, &s, s.thread), "asked once more, and answered once");
}

#[gpui_kit::test]
fn words_that_a_late_talk_added_after_the_question_are_asked_about_anew(cx: &mut TestAppContext) {
    let _store = no_accounts("dictation-leave-late");
    let s = scene(cx, BASE + 20);
    keep_words(cx, &s, s.thread, s.shell, 1, "fix the login");
    press_pane(cx, &s, s.thread, false);
    time_goes_by(cx, &s, Duration::from_secs(1));
    // The last words of another talk come before the press that would have been the answer: nobody has read them, and the keyboard is elsewhere still.
    keep_words(cx, &s, s.thread, s.shell, 2, "and run it");
    assert_eq!(kept_in(cx, &s, s.thread).as_deref(), Some("fix the login and run it"), "the second phrase is added to the first, and nothing that was said is lost");
    press_pane(cx, &s, s.thread, false);
    assert!(holds_pane(cx, &s, s.thread), "the press is not a yes: it asks about the words that are there now");
    assert!(kept_is_asked(cx, &s, 1), "{:?}", asked(cx, &s));
    time_goes_by(cx, &s, Duration::from_secs(1));
    press_pane(cx, &s, s.thread, false);
    assert!(!holds_pane(cx, &s, s.thread), "the press after the time to read the new question is its answer");
}

#[gpui_kit::test]
fn words_kept_over_the_screen_of_a_shell_are_asked_about_too(cx: &mut TestAppContext) {
    let _store = no_accounts("dictation-leave-screen");
    let s = scene(cx, BASE + 30);
    keep_words(cx, &s, s.shell, s.thread, 1, "git status");
    assert_eq!(on_the_screen(cx, &s, s.shell).as_deref(), Some("git status"), "the shell keeps them over its screen");
    press_pane(cx, &s, s.shell, false);
    assert!(holds_pane(cx, &s, s.shell), "nothing is closed by the first press");
    assert!(kept_is_asked(cx, &s, 1), "{:?}", asked(cx, &s));
    assert_eq!(on_the_screen(cx, &s, s.shell).as_deref(), Some("git status"), "and the shell still keeps them");
    time_goes_by(cx, &s, Duration::from_secs(1));
    press_pane(cx, &s, s.shell, false);
    assert!(!holds_pane(cx, &s, s.shell), "the press after the time to read it closes the shell");
}

#[gpui_kit::test]
fn a_pane_that_keeps_nothing_closes_at_once_and_so_does_one_whose_words_were_put_in_or_let_go(cx: &mut TestAppContext) {
    let _store = no_accounts("dictation-leave-none");
    let s = scene(cx, BASE + 40);
    keep_words(cx, &s, s.thread, s.shell, 1, "fix the login");
    // The shell keeps nothing, and the Thread that does is not the pane that is closed.
    press_pane(cx, &s, s.shell, false);
    assert!(!holds_pane(cx, &s, s.shell), "a pane that keeps no words closes at once, whatever another pane keeps");
    assert!(nothing_is_asked(cx, &s), "{:?}", asked(cx, &s));
    // The words are put in: they are in the field, and the Thread keeps none to lose.
    put_in(cx, &s, s.thread);
    assert_eq!(kept_in(cx, &s, s.thread), None, "nothing is kept over the field once they are in it");
    assert!(draft_of(cx, &s, s.thread).contains("fix the login"), "they are in the field: {:?}", draft_of(cx, &s, s.thread));
    let other = another_tab(cx, &s, BASE + 50, "two");
    keep_words(cx, &s, other[1], s.thread, 2, "and run it");
    let_go(cx, &s, other[1]);
    press_pane(cx, &s, other[1], false);
    assert!(!holds_pane(cx, &s, other[1]), "words that were let go are no loss: the Thread closes at once");
    assert!(nothing_is_asked(cx, &s), "{:?}", asked(cx, &s));
}

#[gpui_kit::test]
fn words_kept_in_the_thread_of_a_tab_out_of_sight_are_asked_about_by_the_close_of_that_tab_and_by_no_other(cx: &mut TestAppContext) {
    let _store = no_accounts("dictation-leave-tab");
    let s = scene(cx, BASE + 60);
    let [_, there] = another_tab(cx, &s, BASE + 70, "two");
    let _ = another_tab(cx, &s, BASE + 80, "three");
    // The talk began in the Thread of the second tab and its words came when the keyboard was in the first: they are the second Thread's, whatever tab is in front.
    keep_words(cx, &s, there, s.shell, 1, "fix the login");
    assert_eq!(kept_in(cx, &s, there).as_deref(), Some("fix the login"));
    press_tab(cx, &s, 0, false);
    assert_eq!(tabs(cx, &s), 2, "the tab in front keeps no words, so it closes at once");
    assert!(nothing_is_asked(cx, &s), "{:?}", asked(cx, &s));
    // The second tab is the first now.
    press_tab(cx, &s, 0, false);
    assert_eq!(tabs(cx, &s), 2, "the tab of the Thread that keeps words is asked about");
    assert!(kept_is_asked(cx, &s, 1), "{:?}", asked(cx, &s));
    time_goes_by(cx, &s, Duration::from_secs(1));
    press_tab(cx, &s, 0, true);
    assert_eq!(tabs(cx, &s), 2, "a double click is no answer");
    time_goes_by(cx, &s, Duration::from_secs(1));
    press_tab(cx, &s, 0, false);
    assert_eq!(tabs(cx, &s), 1, "the press after the time to read the question closes the tab of the Thread");
}

#[gpui_kit::test]
fn closing_the_other_tabs_asks_when_a_pane_that_keeps_words_is_among_them(cx: &mut TestAppContext) {
    let _store = no_accounts("dictation-leave-others-tabs");
    let s = scene(cx, BASE + 90);
    let [_, there] = another_tab(cx, &s, BASE + 100, "two");
    let _ = another_tab(cx, &s, BASE + 110, "three");
    keep_words(cx, &s, there, s.shell, 1, "fix the login");
    press_others_of_tab(cx, &s, 0);
    assert_eq!(tabs(cx, &s), 3, "the tab of the Thread would close, so nothing is closed by the first press");
    assert!(kept_is_asked(cx, &s, 1), "{:?}", asked(cx, &s));
    time_goes_by(cx, &s, Duration::from_secs(1));
    press_others_of_tab(cx, &s, 0);
    assert_eq!(tabs(cx, &s), 1, "the press after the time to read it closes the others");
}

#[gpui_kit::test]
fn closing_the_other_tabs_asks_nothing_when_the_tab_of_the_words_is_the_one_that_stays(cx: &mut TestAppContext) {
    let _store = no_accounts("dictation-leave-others-stays");
    let s = scene(cx, BASE + 120);
    let [_, kept] = another_tab(cx, &s, BASE + 130, "two");
    let _ = another_tab(cx, &s, BASE + 140, "three");
    keep_words(cx, &s, kept, s.shell, 1, "run the tests");
    press_others_of_tab(cx, &s, 1);
    assert_eq!(tabs(cx, &s), 1, "the Thread that keeps words stays, so the others close at once");
    assert!(nothing_is_asked(cx, &s), "{:?}", asked(cx, &s));
    assert!(holds_pane(cx, &s, kept), "the tab that stays is as it was");
    assert_eq!(kept_in(cx, &s, kept).as_deref(), Some("run the tests"), "and so are its words");
}

#[gpui_kit::test]
fn closing_the_other_panes_asks_when_the_pane_that_keeps_words_is_among_them(cx: &mut TestAppContext) {
    let _store = no_accounts("dictation-leave-others-panes");
    let s = scene(cx, BASE + 150);
    keep_words(cx, &s, s.thread, s.shell, 1, "fix the login");
    press_others_of_pane(cx, &s, s.shell);
    assert!(holds_pane(cx, &s, s.thread), "the Thread would close, so nothing is closed by the first press");
    assert!(kept_is_asked(cx, &s, 1), "{:?}", asked(cx, &s));
    time_goes_by(cx, &s, Duration::from_secs(1));
    press_others_of_pane(cx, &s, s.shell);
    assert!(holds_pane(cx, &s, s.shell), "the pane that stays is never asked about");
    assert!(!holds_pane(cx, &s, s.thread), "the press after the time to read the question closes the others");
}

#[gpui_kit::test]
fn closing_the_other_panes_asks_nothing_when_the_pane_that_keeps_words_is_the_one_that_stays(cx: &mut TestAppContext) {
    let _store = no_accounts("dictation-leave-others-keeps");
    let s = scene(cx, BASE + 160);
    keep_words(cx, &s, s.thread, s.shell, 1, "fix the login");
    press_others_of_pane(cx, &s, s.thread);
    assert!(holds_pane(cx, &s, s.thread), "the Thread that keeps words stays");
    assert!(!holds_pane(cx, &s, s.shell), "and the other is closed at once");
    assert!(nothing_is_asked(cx, &s), "{:?}", asked(cx, &s));
    assert_eq!(kept_in(cx, &s, s.thread).as_deref(), Some("fix the login"), "its words are as they were");
}

#[gpui_kit::test]
fn the_tabs_that_were_chosen_are_asked_about_once_when_a_pane_that_keeps_words_is_among_them(cx: &mut TestAppContext) {
    let _store = no_accounts("dictation-leave-chosen");
    let s = scene(cx, BASE + 170);
    let [_, there] = another_tab(cx, &s, BASE + 180, "two");
    let _ = another_tab(cx, &s, BASE + 190, "three");
    keep_words(cx, &s, there, s.shell, 1, "fix the login");
    press_chosen(cx, &s, 0, 1);
    assert_eq!(tabs(cx, &s), 3, "nothing is closed by the first press");
    assert!(kept_is_asked(cx, &s, 1), "{:?}", asked(cx, &s));
    time_goes_by(cx, &s, Duration::from_secs(1));
    press_chosen_again(cx, &s);
    assert_eq!(tabs(cx, &s), 1, "the press after the time to read it closes the chosen tabs");
}

#[gpui_kit::test]
fn two_panes_that_keep_words_are_one_question_that_counts_them(cx: &mut TestAppContext) {
    let _store = no_accounts("dictation-leave-two");
    let s = scene(cx, BASE + 200);
    let _ = another_tab(cx, &s, BASE + 210, "two");
    keep_words(cx, &s, s.thread, s.shell, 1, "fix the login");
    keep_words(cx, &s, s.shell, s.thread, 2, "git status");
    press_tab(cx, &s, 0, false);
    assert_eq!(tabs(cx, &s), 2, "nothing is closed by the first press");
    assert!(kept_is_asked(cx, &s, 2), "one question says how many panes keep words: {:?}", asked(cx, &s));
    time_goes_by(cx, &s, Duration::from_secs(1));
    press_tab(cx, &s, 0, false);
    assert_eq!(tabs(cx, &s), 1, "and one press after the reading answers it for both");
}

#[gpui_kit::test]
fn the_words_of_a_call_and_the_words_a_talk_kept_are_asked_about_one_after_the_other_and_neither_twice(cx: &mut TestAppContext) {
    let _store = no_accounts("dictation-leave-call");
    let s = scene(cx, BASE + 220);
    let _ = another_tab(cx, &s, BASE + 230, "two");
    keep_words(cx, &s, s.thread, s.shell, 1, "fix the login");
    cx.update(|cx| s.workspace.update(cx, |ws, _| ws.voice_hold_unsent(Some(s.shell), "Codex", Some("fix the parser"))));
    press_tab(cx, &s, 0, false);
    assert_eq!(tabs(cx, &s), 2, "nothing is closed by the first press");
    assert!(asked(cx, &s).iter().any(|note| note.contains("Codex")), "the call's words are asked about first: {:?}", asked(cx, &s));
    assert!(nothing_is_asked(cx, &s), "and one question stands at a time: {:?}", asked(cx, &s));
    time_goes_by(cx, &s, Duration::from_secs(1));
    press_tab(cx, &s, 0, false);
    assert_eq!(tabs(cx, &s), 2, "the yes to the call asks about the kept words next, and nothing is closed");
    assert!(kept_is_asked(cx, &s, 1), "{:?}", asked(cx, &s));
    assert!(asked(cx, &s).iter().all(|note| !note.contains("Codex")), "the call's question went with its yes: {:?}", asked(cx, &s));
    time_goes_by(cx, &s, Duration::from_secs(1));
    press_tab(cx, &s, 0, false);
    assert_eq!(tabs(cx, &s), 1, "the call is not asked about again, and the yes to the kept words closes the tab");
}
