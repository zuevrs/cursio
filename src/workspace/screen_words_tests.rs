//! A talk that began on a program's own screen, a shell with half a line typed on it, and found the place changed when its words came (`screen_words.rs`, `dictation_target.rs`): the keyboard went to
//! another pane, to another tab, or went and came back. The words are KEPT with the screen they were said for and are typed nowhere: not a byte of them reaches any terminal, the half line that the
//! person typed is as they left it, and Return is never pressed. `Insert` is the person's own press and still presses no Return. The window is GPUI's test window over panes that no server knows;
//! the programs of the panes are stand-ins, nothing runs and nothing is heard.

use super::dictation_target::Arrival;
use super::dictation_target_tests::{Scene, another_tab, arrive, begin, bytes_of, draft_of, everything_sent, go_to, kept_in, say, say_and_send, scene};
use super::limit_continue_window_tests::no_accounts;
use super::popover_kit::{click, drawn};
use super::*;
use crate::chat_ui::Dictated;
use gpui_kit::TestAppContext;

/// What the pane `id` keeps over its program's screen.
fn kept_on(cx: &mut TestAppContext, s: &Scene, id: PaneId) -> Option<String> {
    cx.update(|cx| s.workspace.read(cx).screen_words_for_test(id))
}

/// The person typed `text` on the line of the shell and has not pressed Return: half a command, which is theirs.
fn half_typed(cx: &mut TestAppContext, s: &Scene, text: &str) {
    if text.is_empty() {
        return;
    }
    cx.update(|cx| {
        s.workspace.read(cx).panes[&s.shell].terminal.read(cx).input(text.as_bytes().to_vec());
    });
}

/// What was sent to the terminal of `pane` after `before`, as text.
fn sent_since(cx: &mut TestAppContext, s: &Scene, pane: PaneId, before: usize) -> String {
    bytes_of(cx, s, pane)[before..].iter().map(|bytes| String::from_utf8_lossy(bytes).into_owned()).collect()
}

/// `Insert` of the line over the pane `id`, as the button does it.
fn insert(cx: &mut TestAppContext, s: &Scene, id: PaneId) {
    cx.update_window(s.handle, |_, window, cx| s.workspace.update(cx, |ws, cx| ws.insert_screen_words_for_test(id, window, cx))).unwrap();
    cx.run_until_parked();
}

/// The names that the line over the pane `id` and its parts go by, in the order that the registry lists them.
fn names(id: PaneId) -> Vec<String> {
    let mut all = vec![
        format!("{}-{id}", screen_words::NAME),
        format!("{}-{id}", screen_words::WORDS),
        format!("{}-{id}", screen_words::INSERT),
        format!("{}-{id}", screen_words::DISMISS),
    ];
    all.sort();
    all
}

/// The line between the window and the program of the pane `id` is cut (`cut`) or mended: a paste is then sent nowhere and kept nowhere (`Terminal::input_typed`), and the pane says so itself.
fn cut_the_line(cx: &mut TestAppContext, s: &Scene, id: PaneId, cut: bool) {
    cx.update(|cx| {
        let terminal = s.workspace.read(cx).panes[&id].terminal.clone();
        terminal.update(cx, |terminal, _| terminal.reconnecting = cut);
    });
}

/// The talk `talk` begins with the keyboard in the shell, which has `typed` on its line; then the keyboard is taken to `to`. Gives the seat and what every terminal had been asked to send by then.
fn began_on_the_shell(cx: &mut TestAppContext, s: &Scene, talk: u64, typed: &str, to: PaneId) -> (DictationSeat, Vec<Vec<Vec<u8>>>) {
    go_to(cx, s, s.shell);
    half_typed(cx, s, typed);
    let seat = begin(cx, s, talk);
    go_to(cx, s, to);
    (seat, everything_sent(cx, s, &[s.shell, s.thread]))
}

#[gpui_kit::test]
fn words_said_on_a_shell_with_half_a_line_typed_are_kept_with_it_when_the_keyboard_went_to_the_thread(cx: &mut TestAppContext) {
    let _store = no_accounts("screen-words-thread");
    let s = scene(cx, 71200);
    let (seat, before) = began_on_the_shell(cx, &s, 1, "git sta", s.thread);
    assert!(before[0].iter().any(|bytes| bytes == b"git sta"), "the half line is what the shell was told, and it stays the person's");
    assert_eq!(arrive(cx, &s, &seat, true, &say_and_send("tus")), Arrival::Kept, "the screen they were said for keeps them");
    assert_eq!(everything_sent(cx, &s, &[s.shell, s.thread]), before, "no byte reached any terminal: the half line is as it was, nothing was typed after it and Return was not pressed");
    assert_eq!(kept_on(cx, &s, s.shell).as_deref(), Some("tus"), "they wait over the shell, without the send word that Return was asked for");
    assert_eq!((draft_of(cx, &s, s.thread), kept_in(cx, &s, s.thread)), (String::new(), None), "the Thread that has the keyboard now is not the place of words that were not said for it");
}

#[gpui_kit::test]
fn a_keyboard_that_left_the_shell_and_came_back_is_a_keyboard_that_left_and_the_words_are_kept(cx: &mut TestAppContext) {
    let _store = no_accounts("screen-words-away-and-back");
    let s = scene(cx, 71210);
    let (seat, before) = began_on_the_shell(cx, &s, 1, "git sta", s.thread);
    go_to(cx, &s, s.shell);
    assert_eq!(arrive(cx, &s, &seat, true, &say("tus")), Arrival::Kept, "the pane in front is the one it was, and the keyboard was away: that is not the same place");
    assert_eq!(everything_sent(cx, &s, &[s.shell, s.thread]), before, "nothing was typed after the half line");
    assert_eq!(kept_on(cx, &s, s.shell).as_deref(), Some("tus"));
}

#[gpui_kit::test]
fn a_shell_of_another_tab_that_has_the_keyboard_when_the_words_come_gets_none_of_them(cx: &mut TestAppContext) {
    let _store = no_accounts("screen-words-tab");
    let s = scene(cx, 71220);
    let [other_shell, other_thread] = another_tab(cx, &s, 71230, "two");
    let panes = [s.shell, s.thread, other_shell, other_thread];
    go_to(cx, &s, s.shell);
    half_typed(cx, &s, "git sta");
    let seat = begin(cx, &s, 1);
    go_to(cx, &s, other_shell);
    let before = everything_sent(cx, &s, &panes);
    assert_eq!(arrive(cx, &s, &seat, true, &say_and_send("tus")), Arrival::Kept);
    assert_eq!(everything_sent(cx, &s, &panes), before, "the shell that has the keyboard now was not typed into, and neither was the one the words were said for");
    assert_eq!(kept_on(cx, &s, s.shell).as_deref(), Some("tus"), "they are kept with the shell they were said in");
    assert_eq!(kept_on(cx, &s, other_shell), None, "and the shell that has the keyboard now keeps nothing");
}

#[gpui_kit::test]
fn the_computer_in_front_not_being_the_one_the_talk_began_on_keeps_the_words_and_types_nothing(cx: &mut TestAppContext) {
    let _store = no_accounts("screen-words-computer");
    let s = scene(cx, 71240);
    go_to(cx, &s, s.shell);
    let seat = begin(cx, &s, 1);
    let before = everything_sent(cx, &s, &[s.shell, s.thread]);
    assert_eq!(arrive(cx, &s, &seat, false, &say_and_send("tus")), Arrival::Kept);
    assert_eq!(everything_sent(cx, &s, &[s.shell, s.thread]), before);
    assert_eq!(kept_on(cx, &s, s.shell).as_deref(), Some("tus"));
}

#[gpui_kit::test]
fn insert_puts_the_kept_words_after_the_half_line_with_no_return_and_the_shell_has_the_keyboard(cx: &mut TestAppContext) {
    let _store = no_accounts("screen-words-insert");
    let s = scene(cx, 71250);
    let (seat, _) = began_on_the_shell(cx, &s, 1, "git sta", s.thread);
    assert_eq!(arrive(cx, &s, &seat, true, &say_and_send("tus")), Arrival::Kept);
    let before = bytes_of(cx, &s, s.shell).len();
    let thread_before = bytes_of(cx, &s, s.thread);
    insert(cx, &s, s.shell);
    let typed = sent_since(cx, &s, s.shell, before);
    assert_eq!(typed, "tus ", "pasted at the cursor, with a space for what is typed next, and nothing else");
    assert!(!typed.contains('\r') && !typed.contains('\n'), "Return is the person's: {typed:?}");
    assert_eq!(kept_on(cx, &s, s.shell), None, "the words are in, and not kept twice");
    assert_eq!(bytes_of(cx, &s, s.thread), thread_before, "no other terminal was touched");
    let focused = cx.update(|cx| s.workspace.read(cx).tabs[s.workspace.read(cx).active].focused);
    assert_eq!(focused, s.shell, "the keyboard is on the screen that the words were put on");
}

#[gpui_kit::test]
fn the_cross_lets_the_kept_words_go_and_types_nothing(cx: &mut TestAppContext) {
    let _store = no_accounts("screen-words-dismiss");
    let s = scene(cx, 71260);
    let (seat, before) = began_on_the_shell(cx, &s, 1, "rm -rf ", s.thread);
    assert_eq!(arrive(cx, &s, &seat, true, &say("build")), Arrival::Kept);
    let had = cx.update(|cx| s.workspace.update(cx, |ws, cx| ws.dismiss_screen_words_for_test(s.shell, cx)));
    assert!(had, "there were words to let go of");
    assert_eq!(kept_on(cx, &s, s.shell), None);
    assert_eq!(everything_sent(cx, &s, &[s.shell, s.thread]), before, "and nothing was typed: not the words, and not Return");
    assert!(!cx.update(|cx| s.workspace.update(cx, |ws, cx| ws.dismiss_screen_words_for_test(s.shell, cx))), "a second press has nothing to let go of");
}

#[gpui_kit::test]
fn two_phrases_that_were_kept_on_one_screen_wait_in_the_order_they_came_on_one_line(cx: &mut TestAppContext) {
    let _store = no_accounts("screen-words-two");
    let s = scene(cx, 71270);
    let (first, _) = began_on_the_shell(cx, &s, 1, "", s.thread);
    assert_eq!(arrive(cx, &s, &first, true, &say("fix the")), Arrival::Kept);
    let (second, _) = began_on_the_shell(cx, &s, 2, "", s.thread);
    assert_eq!(arrive(cx, &s, &second, true, &say("login test")), Arrival::Kept);
    assert_eq!(kept_on(cx, &s, s.shell).as_deref(), Some("fix the login test"), "nothing that was said is lost to the phrase after it");
}

#[gpui_kit::test]
fn a_send_word_said_alone_keeps_nothing_and_presses_nothing(cx: &mut TestAppContext) {
    let _store = no_accounts("screen-words-bare-send");
    let s = scene(cx, 71280);
    let (seat, before) = began_on_the_shell(cx, &s, 1, "make install", s.thread);
    assert_eq!(arrive(cx, &s, &seat, true, &say_and_send("")), Arrival::Gone, "a Return that was asked for in another place is not pressed here");
    assert_eq!(everything_sent(cx, &s, &[s.shell, s.thread]), before, "the half line is not run");
    assert_eq!(kept_on(cx, &s, s.shell), None, "and there are no words to keep");
}

#[gpui_kit::test]
fn a_line_break_in_the_kept_words_is_never_pasted_as_a_return(cx: &mut TestAppContext) {
    let _store = no_accounts("screen-words-break");
    let s = scene(cx, 71290);
    let (seat, _) = began_on_the_shell(cx, &s, 1, "echo ", s.thread);
    let said = Dictated { words: "ls\n-la\r\n".into(), literal: "ls\n-la\r\n".into(), send: false };
    assert_eq!(arrive(cx, &s, &seat, true, &said), Arrival::Kept);
    assert_eq!(kept_on(cx, &s, s.shell).as_deref(), Some("ls -la"), "kept on one line");
    let before = bytes_of(cx, &s, s.shell).len();
    insert(cx, &s, s.shell);
    let typed = sent_since(cx, &s, s.shell, before);
    assert!(!typed.contains('\r') && !typed.contains('\n'), "Insert never presses Return: {typed:?}");
    assert!(typed.contains("ls -la"), "{typed:?}");
}

#[gpui_kit::test]
fn a_shell_that_was_closed_while_the_talk_went_on_keeps_nothing_and_no_other_pane_gets_the_words(cx: &mut TestAppContext) {
    let _store = no_accounts("screen-words-closed");
    let s = scene(cx, 71300);
    let (seat, before) = began_on_the_shell(cx, &s, 1, "git sta", s.thread);
    cx.update_window(s.handle, |_, window, cx| s.workspace.update(cx, |ws, cx| ws.close_pane_of_test(s.shell, window, cx))).unwrap();
    cx.run_until_parked();
    assert_eq!(arrive(cx, &s, &seat, true, &say_and_send("tus")), Arrival::Gone, "the pane is gone");
    assert_eq!(bytes_of(cx, &s, s.thread), before[1], "the Thread's terminal got nothing: no word and no Return");
    assert_eq!(kept_on(cx, &s, s.shell), None);
}

#[gpui_kit::test]
fn the_kept_words_are_a_line_over_the_screen_with_insert_and_a_cross_and_over_no_other_pane(cx: &mut TestAppContext) {
    let _store = no_accounts("screen-words-line");
    let s = scene(cx, 71310);
    assert!(drawn(cx, s.handle, screen_words::NAME).is_empty(), "nothing is kept, so there is no line");
    let (seat, _) = began_on_the_shell(cx, &s, 1, "git sta", s.thread);
    assert_eq!(arrive(cx, &s, &seat, true, &say("tus")), Arrival::Kept);
    assert_eq!(drawn(cx, s.handle, screen_words::NAME), names(s.shell), "the line, its words, its button and its cross, over the screen that the words were said for and over no other");
    // The button is the person's own press: the words go in and the line is gone with them.
    let before = bytes_of(cx, &s, s.shell).len();
    click(cx, s.handle, screen_words::NAME, &format!("{}-{}", screen_words::INSERT, s.shell));
    cx.run_until_parked();
    assert_eq!(sent_since(cx, &s, s.shell, before), "tus ", "the press on Insert pastes the words and presses no Return");
    assert!(drawn(cx, s.handle, screen_words::NAME).is_empty(), "the words are in: the line goes");
}

#[gpui_kit::test]
fn insert_while_the_line_to_the_program_is_cut_pastes_nothing_and_the_words_wait_until_it_is_back(cx: &mut TestAppContext) {
    let _store = no_accounts("screen-words-cut-insert");
    let s = scene(cx, 71320);
    let (seat, _) = began_on_the_shell(cx, &s, 1, "git sta", s.thread);
    assert_eq!(arrive(cx, &s, &seat, true, &say("tus")), Arrival::Kept);
    cut_the_line(cx, &s, s.shell, true);
    let before = bytes_of(cx, &s, s.shell).len();
    insert(cx, &s, s.shell);
    assert_eq!(bytes_of(cx, &s, s.shell).len(), before, "a paste on a cut line is sent nowhere and kept nowhere: the pane was asked nothing");
    assert_eq!(kept_on(cx, &s, s.shell).as_deref(), Some("tus"), "so the words wait where they are");
    cut_the_line(cx, &s, s.shell, false);
    insert(cx, &s, s.shell);
    assert_eq!(sent_since(cx, &s, s.shell, before), "tus ", "and go in, as ever, when the line is back");
    assert_eq!(kept_on(cx, &s, s.shell), None);
}

#[gpui_kit::test]
fn words_that_come_for_the_same_screen_while_its_line_is_cut_are_kept_and_nothing_is_typed(cx: &mut TestAppContext) {
    let _store = no_accounts("screen-words-cut-arrival");
    let s = scene(cx, 71330);
    go_to(cx, &s, s.shell);
    let seat = begin(cx, &s, 1);
    let before = everything_sent(cx, &s, &[s.shell, s.thread]);
    cut_the_line(cx, &s, s.shell, true);
    assert_eq!(arrive(cx, &s, &seat, true, &say_and_send("tus")), Arrival::Kept, "the place is the same, and the line to the program is cut");
    assert_eq!(everything_sent(cx, &s, &[s.shell, s.thread]), before, "the pane was asked nothing: not the words and not Return");
    assert_eq!(kept_on(cx, &s, s.shell).as_deref(), Some("tus"), "they wait over the screen, without the send word");
}
