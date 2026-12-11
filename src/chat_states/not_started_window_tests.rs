//! What the band of a Thread says when its start could not happen: its program went without a word in a folder that it was asked to start in and that is gone, and its pane could not be
//! started at all. The pane is the room's own (`window_tests::room_of`), and what the server would say of it is told by hand; no program is run.

use super::window_tests::{room_of, spots};
use super::*;
use crate::session::Incoming;
use crate::testkit::scratch::Scratch;
use gpui_kit::TestAppContext;

/// What the server says of a pane that it could not run the shell of (`pty::spawn_shell`).
const SAID: &str = "cannot start /bin/sh: there are too many programs running";

/// The line that a Thread of Claude Code is started with, for a program that is on every computer the tests run on: the band offers the agent's own screen only for one that is.
fn line() -> String {
    let program = if cfg!(windows) { "cmd" } else { "/bin/sh" };
    format!("\"$CURSIO_BIN\" acp --name \"Claude Code\" -- {program}")
}

#[gpui_kit::test]
fn a_thread_that_never_spoke_in_a_folder_that_is_gone_says_that_the_folder_is_gone(cx: &mut TestAppContext) {
    let room = room_of(cx, true, Vec::new());
    let scratch = Scratch::new("band-gone");
    let gone = scratch.path().join("project");
    cx.update(|cx| {
        room.terminal.update(cx, |terminal, cx| {
            terminal.started_as(&line());
            // A pane that is asked for a folder that is not there is started where the server is, and a look that cannot tell where the program works leaves the pane's folder as it was.
            terminal.asked_in = Some(gone.clone());
            terminal.cwd = Some(gone.clone());
            // The program goes without a word, and the shell is back in front.
            terminal.process_is("zsh", cx);
        });
    });
    let says = cx.update(|cx| room.states.read(cx).line(cx));
    assert!(says.contains(&ended::folder_gone_line(&gone)), "the band names the folder that is gone and not only that the agent stopped: {says}");
}

#[gpui_kit::test]
fn a_thread_that_never_spoke_in_a_folder_that_is_there_says_only_that_it_stopped(cx: &mut TestAppContext) {
    let room = room_of(cx, true, Vec::new());
    let scratch = Scratch::new("band-there");
    let there = scratch.create().to_path_buf();
    cx.update(|cx| {
        room.terminal.update(cx, |terminal, cx| {
            terminal.started_as(&line());
            terminal.asked_in = Some(there.clone());
            terminal.cwd = Some(there.clone());
            terminal.process_is("zsh", cx);
        });
    });
    let says = cx.update(|cx| room.states.read(cx).line(cx));
    assert!(!says.contains(&ended::folder_gone_line(&there)), "{says}");
}

#[gpui_kit::test]
fn a_thread_whose_pane_could_not_be_started_says_why_in_the_servers_words_and_has_the_ways_on_that_a_start_has(cx: &mut TestAppContext) {
    let room = room_of(cx, true, Vec::new());
    cx.update(|cx| {
        room.terminal.update(cx, |terminal, cx| {
            terminal.started_as(&line());
            terminal.hear_server_in_test(vec![Incoming::Problem(SAID.into()), Incoming::Exited(127)], cx);
        });
    });
    let states = room.states.clone();
    let state = cx.update(|cx| states.read(cx).state(cx));
    assert!(matches!(state, State::Ended(Ended { why: Why::NotStarted, .. })), "{state:?}");
    let says = cx.update(|cx| states.read(cx).line(cx));
    assert!(says.contains(&ended::not_started_line("Claude Code", Some("/bin/sh: there are too many programs running"))), "the band says what the server said: {says}");
    let seen = spots(cx, room.handle);
    for name in ["chat-ended", "chat-ended-line", "chat-ended-resume", "chat-ended-terminal", "chat-ended-close"] {
        assert!(seen.contains_key(name), "{name} is not drawn; what is: {:?}", seen.keys().collect::<Vec<_>>());
    }
}
