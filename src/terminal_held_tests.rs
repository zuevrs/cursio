//! What is typed into a pane whose shell has not been asked for yet (b510, his form `small4` of 2026-10-31): a RESTORED pane, or a new one that
//! is not laid out yet, waits to be told its size, and the keys of a person in that moment were dropped. They are kept (`Terminal::held_input`)
//! and go out ONCE, with the request that starts the shell; never again after the start; never for a pane whose program is not the login shell
//! (a program in its place, a command typed into it, an agent that is brought back); and never more than `MOST_HELD`. The Terminal alone, with
//! the session closed: a window draws its panes in the first frame, which asks for the shell before a test can type.

use super::*;
use crate::theme::{Appearance, Theme};
use gpui_kit::{AppContext as _, Entity, TestAppContext};

/// A pane that has not been asked to start, with `input` as the command that its start is to type (none: the login shell).
fn waiting(cx: &mut TestAppContext, id: u32, input: Option<&str>) -> (Session, Entity<Terminal>) {
    let session = Session::connect(false).expect("a server inside the test");
    session.close();
    let palette = Theme::new(Appearance::Dark).term;
    let input = input.map(str::to_string);
    let terminal = cx.update(|cx| cx.new(|cx| Terminal::spawn(&session, id, None, input, 100, palette, cx)));
    session.unregister(id);
    (session, terminal)
}

fn held(cx: &mut TestAppContext, terminal: &Entity<Terminal>) -> Vec<u8> {
    cx.update(|cx| terminal.read(cx).held_typing())
}

fn handed_on(cx: &mut TestAppContext, terminal: &Entity<Terminal>) -> Vec<Vec<u8>> {
    cx.update(|cx| terminal.read(cx).handed_on_at_start())
}

/// The pane is told its size, as the first frame does, which asks the server for the shell.
fn start(cx: &mut TestAppContext, terminal: &Entity<Terminal>, cols: u16) -> bool {
    cx.update(|cx| terminal.update(cx, |terminal, _| terminal.set_size(cols, 30, 8.0, 16.0)))
}

#[gpui_kit::test]
fn keys_typed_before_the_shell_is_asked_for_are_kept_and_go_out_once_with_its_start(cx: &mut TestAppContext) {
    let (_session, terminal) = waiting(cx, 61, None);
    cx.update(|cx| {
        let pane = terminal.read(cx);
        assert!(!pane.write(b"git st".as_slice()), "a key typed now is not sent now ...");
        assert!(!pane.input(b"atus\r".as_slice()), "a paste is the same, behind it");
    });
    assert_eq!(held(cx, &terminal), b"git status\r", "... it is kept, whole and in order");
    assert!(handed_on(cx, &terminal).is_empty(), "the shell has not been asked for");
    start(cx, &terminal, 100);
    assert_eq!(handed_on(cx, &terminal), vec![b"git status\r".to_vec()], "what was typed went out once, with the start");
    assert!(held(cx, &terminal).is_empty(), "and nothing of it is left to be sent again");
    // After the start a key goes as it always did, and is not kept.
    cx.update(|cx| terminal.read(cx).write(b"x".as_slice()));
    assert!(held(cx, &terminal).is_empty(), "a key typed after the start is not kept");
    // The pane is told its size again, a window is made wider: no start, nothing handed on.
    start(cx, &terminal, 120);
    assert_eq!(handed_on(cx, &terminal).len(), 1, "it was handed on once, and not again");
}

#[gpui_kit::test]
fn a_pane_that_is_never_laid_out_starts_by_itself_and_hands_on_what_was_typed_when_it_does(cx: &mut TestAppContext) {
    let (_session, terminal) = waiting(cx, 62, None);
    cx.update(|cx| terminal.read(cx).write(b"ls\r".as_slice()));
    // A tab in the background or a window that is hidden is never drawn: the pane starts at a default size after 250 ms (`_grace`).
    cx.executor().advance_clock(Duration::from_millis(300));
    cx.run_until_parked();
    assert_eq!(handed_on(cx, &terminal), vec![b"ls\r".to_vec()], "the start that the grace brings hands on what was kept");
    assert!(held(cx, &terminal).is_empty());
}

#[gpui_kit::test]
fn a_pane_whose_program_is_not_the_login_shell_keeps_nothing_and_hands_nothing_on(cx: &mut TestAppContext) {
    // A command that is typed into the shell at its start: the pane is an agent's, or a program's (`input`).
    let (_session, command) = waiting(cx, 63, Some("claude --resume x\r"));
    cx.update(|cx| command.read(cx).write(b"q".as_slice()));
    assert!(held(cx, &command).is_empty(), "a pane that is started with a command keeps no key");
    start(cx, &command, 100);
    assert!(handed_on(cx, &command).is_empty());

    // A program that is run in the place of the shell.
    let (_session, program) = waiting(cx, 64, None);
    cx.update(|cx| program.update(cx, |terminal, _| terminal.program = Some(vec!["htop".to_string()])));
    cx.update(|cx| program.read(cx).write(b"q".as_slice()));
    assert!(held(cx, &program).is_empty(), "a program in place of the shell is sent nothing");
    start(cx, &program, 100);
    assert!(handed_on(cx, &program).is_empty());

    // An agent that is brought back to a session, told by the pane before it speaks.
    let (_session, resumed) = waiting(cx, 65, None);
    cx.update(|cx| resumed.update(cx, |terminal, cx| terminal.mark_resuming("Claude Code", Some("sess-x".to_string()), false, cx)));
    cx.update(|cx| resumed.read(cx).write(b"hello".as_slice()));
    assert!(held(cx, &resumed).is_empty(), "an agent that is resumed is sent nothing that was typed before it was up");

    // A pane that waits for its turn or for a lookup (`hold_launch`) is an agent's too.
    let (_session, staggered) = waiting(cx, 66, None);
    cx.update(|cx| staggered.update(cx, |terminal, _| terminal.hold_for_switch_lookup()));
    cx.update(|cx| staggered.read(cx).write(b"hello".as_slice()));
    assert!(held(cx, &staggered).is_empty(), "a launch that is held for the agent keeps no key");
}

#[gpui_kit::test]
fn what_a_pane_keeps_for_its_start_is_bounded_and_a_paste_that_does_not_fit_is_dropped_whole(cx: &mut TestAppContext) {
    let (_session, terminal) = waiting(cx, 67, None);
    cx.update(|cx| {
        let pane = terminal.read(cx);
        pane.input(b"first".as_slice());
        pane.input(vec![b'x'; MOST_HELD + 1]);
    });
    assert_eq!(held(cx, &terminal), b"first", "a paste that does not fit is dropped whole, never cut in the middle");
    cx.update(|cx| terminal.read(cx).input(b" and more".as_slice()));
    assert_eq!(held(cx, &terminal), b"first and more", "what fits after it is still kept");
    start(cx, &terminal, 100);
    assert_eq!(handed_on(cx, &terminal), vec![b"first and more".to_vec()]);
}

#[gpui_kit::test]
fn a_started_pane_that_the_server_restarts_as_a_new_pane_starts_with_nothing_kept(cx: &mut TestAppContext) {
    // `Restart shell` makes a new pane (a new number) in the old one's place: its Terminal is a new one with nothing in it, so what the first
    // pane was handed once is never handed to the second.
    let (_session, first) = waiting(cx, 68, None);
    cx.update(|cx| first.read(cx).write(b"one".as_slice()));
    start(cx, &first, 100);
    assert_eq!(handed_on(cx, &first), vec![b"one".to_vec()]);
    let (_session, second) = waiting(cx, 69, None);
    start(cx, &second, 100);
    assert!(handed_on(cx, &second).is_empty(), "a second start hands on nothing that the first one was given");
}
