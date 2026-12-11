//! A pane that ends before the program of its Thread has said a word (`Terminal::thread_not_started`): the Thread is over, saying that its pane could not be started and what the server
//! said of it, where it said `Starting` for ever with no cause and no way out; and what such a pane remembers of the folder that it was asked to start in (`asked_in`). The pane is made as
//! the window makes it and nothing is started: every test says what the server would say.

use super::*;
use crate::chat::Event;
use crate::chat_states::{Why, not_started_in};
use crate::theme::{Appearance, Theme};
use gpui_kit::{AppContext as _, Entity, TestAppContext};

impl Terminal {
    /// What a test of the window says to a pane's terminal as if the server had said it: `handle_events` is private to `terminal`, and this file is a part of it.
    pub(crate) fn hear_server_in_test(&mut self, said: Vec<Incoming>, cx: &mut Context<Self>) {
        self.handle_events(said, cx);
    }
}

/// What the server says of a pane that it could not run the shell of (`pty::spawn_shell`).
const SAID: &str = "cannot start /bin/zsh: there are too many programs running";

/// The line that a Thread's pane is made with: an agent's start, for a program that need not be there, for nothing is run.
const LINE: &str = "\"$CURSIO_BIN\" acp --name \"Claude Code\" -- claude-agent-acp";

/// A pane as the window makes it with `line` in `folder`, which is the Thread's when the line is an agent's start. Nothing of it is run.
fn made(cx: &mut TestAppContext, id: u32, folder: &str, line: Option<&str>) -> (Session, Entity<Terminal>) {
    let session = Session::connect(false).expect("a server inside the test");
    session.close();
    let palette = Theme::new(Appearance::Dark).term;
    let (folder, line) = (PathBuf::from(folder), line.map(str::to_string));
    let terminal = cx.update(|cx| cx.new(|cx| Terminal::spawn(&session, id, Some(folder), line, 100, palette, cx)));
    session.unregister(id);
    (session, terminal)
}

fn hear(cx: &mut TestAppContext, terminal: &Entity<Terminal>, said: Vec<Incoming>) {
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.hear_server_in_test(said, cx)));
    cx.run_until_parked();
}

fn ended_of(cx: &mut TestAppContext, terminal: &Entity<Terminal>) -> Option<Ended> {
    cx.update(|cx| terminal.read(cx).ended())
}

#[gpui_kit::test]
fn a_pane_that_ended_before_its_thread_began_ends_the_thread_and_says_what_the_server_said(cx: &mut TestAppContext) {
    let (_session, terminal) = made(cx, 7410, "/work/app", Some(LINE));
    hear(cx, &terminal, vec![Incoming::Problem(SAID.into()), Incoming::Exited(127)]);
    assert_eq!(ended_of(cx, &terminal), Some(Ended { code: Some(127), why: Why::NotStarted }), "not a program that was not found: the shell never ran");
    let cause = cx.update(|cx| terminal.read(cx).chat().and_then(not_started_in).map(str::to_string));
    assert_eq!(cause.as_deref(), Some("/bin/zsh: there are too many programs running"));
    let over = cx.update(|cx| terminal.read(cx).chat().is_some_and(|log| log.over));
    assert!(over, "the Thread is told that it is over");
}

#[gpui_kit::test]
fn a_pane_that_said_nothing_of_its_trouble_is_a_start_that_did_not_happen_all_the_same(cx: &mut TestAppContext) {
    let (_session, terminal) = made(cx, 7411, "/work/app", Some(LINE));
    hear(cx, &terminal, vec![Incoming::Exited(1)]);
    assert_eq!(ended_of(cx, &terminal), Some(Ended { code: Some(1), why: Why::NotStarted }));
    let cause = cx.update(|cx| terminal.read(cx).chat().and_then(not_started_in).map(str::to_string));
    assert_eq!(cause.as_deref(), Some(""), "no cause, and the band says that it did not start");
}

#[gpui_kit::test]
fn a_pane_whose_program_spoke_is_no_start_that_could_not_happen(cx: &mut TestAppContext) {
    let (_session, terminal) = made(cx, 7412, "/work/app", Some(LINE));
    let hello = Event::Hello { who: "Claude Code".into(), cwd: "/work/app".into(), ready: true, session: None };
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.hears(&[hello], cx)));
    hear(cx, &terminal, vec![Incoming::Exited(1)]);
    assert_eq!(ended_of(cx, &terminal), None, "a program that spoke ends its Thread by the engine's word, which is not this");
}

#[gpui_kit::test]
fn a_shell_that_ended_well_ends_no_thread(cx: &mut TestAppContext) {
    let (_session, terminal) = made(cx, 7413, "/work/app", Some(LINE));
    hear(cx, &terminal, vec![Incoming::Exited(0)]);
    assert_eq!(ended_of(cx, &terminal), None);
}

#[gpui_kit::test]
fn a_pane_with_no_thread_in_it_that_could_not_be_started_has_none_to_end(cx: &mut TestAppContext) {
    let (_session, terminal) = made(cx, 7414, "/work/app", None);
    hear(cx, &terminal, vec![Incoming::Problem(SAID.into()), Incoming::Exited(127)]);
    assert_eq!(ended_of(cx, &terminal), None);
    assert!(cx.update(|cx| terminal.read(cx).chat().is_none()), "a plain shell that could not be started is no conversation");
}

#[gpui_kit::test]
fn a_thread_that_has_ended_keeps_its_end_when_the_server_says_more_of_its_pane(cx: &mut TestAppContext) {
    let (_session, terminal) = made(cx, 7415, "/work/app", Some(LINE));
    hear(cx, &terminal, vec![Incoming::Exited(1)]);
    hear(cx, &terminal, vec![Incoming::Problem(SAID.into()), Incoming::Exited(127)]);
    assert_eq!(ended_of(cx, &terminal), Some(Ended { code: Some(1), why: Why::NotStarted }), "the end that the Thread has is the first");
    let cause = cx.update(|cx| terminal.read(cx).chat().and_then(not_started_in).map(str::to_string));
    assert_eq!(cause.as_deref(), Some(""), "and the log has one note of it");
}

#[gpui_kit::test]
fn the_pane_remembers_the_folder_it_was_asked_for_when_the_server_finds_it_somewhere_else(cx: &mut TestAppContext) {
    let (_session, terminal) = made(cx, 7416, "/work/app", None);
    assert_eq!(cx.update(|cx| terminal.read(cx).asked_in.clone()), Some(PathBuf::from("/work/app")));
    let elsewhere = Incoming::Info { process: "sh".into(), cwd: Some("/work/elsewhere".into()), status: None, ports: Vec::new(), password: false };
    hear(cx, &terminal, vec![elsewhere]);
    let (cwd, asked) = cx.update(|cx| (terminal.read(cx).cwd.clone(), terminal.read(cx).asked_in.clone()));
    assert_eq!(cwd, Some(PathBuf::from("/work/elsewhere")), "the pane's own folder follows the shell");
    assert_eq!(asked, Some(PathBuf::from("/work/app")), "what it was asked for does not");
}
