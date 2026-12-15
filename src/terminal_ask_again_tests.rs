//! A Thread that a layout brings back asks for its rows as soon as the server says its pane runs one, and not by its next beat (`Terminal::expect_thread_again`): a Thread that has rested
//! beats once in three seconds, and a window that waited for the beat showed the program's own screen for that long. The pane is made as the window makes it and nothing is started:
//! every test says what the server would say.

use super::*;
use crate::chat::{Event, Hearing, Next};
use crate::theme::{Appearance, Theme};
use gpui_kit::{AppContext as _, Entity, TestAppContext};

fn key() -> chat::Token {
    chat::Token::parse("00112233445566778899aabbccddeeff").expect("a key")
}

/// What the window writes to the program to have it say its conversation again.
fn resend() -> Vec<u8> {
    chat::input_command(&chat::Input::Resend).into_bytes()
}

fn said(event: &Event) -> Incoming {
    Incoming::Chat(serde_json::to_string(event).expect("an event is words"))
}

fn hello(ready: bool) -> Event {
    Event::Hello { who: "Stand-in".into(), cwd: "/work/app".into(), ready, session: None }
}

/// The server's word about the pane: the program in front of it.
fn info(process: &str) -> Incoming {
    Incoming::Info { process: process.to_string(), cwd: None, status: None, ports: Vec::new(), password: false }
}

fn made(cx: &mut TestAppContext, id: u32) -> (Session, Entity<Terminal>) {
    let session = Session::connect(false).expect("a server inside the test");
    session.close();
    let palette = Theme::new(Appearance::Dark).term;
    let terminal = cx.update(|cx| cx.new(|cx| Terminal::spawn(&session, id, Some(PathBuf::from("/work/app")), None, 100, palette, cx)));
    session.unregister(id);
    (session, terminal)
}

fn hear(cx: &mut TestAppContext, terminal: &Entity<Terminal>, said: Vec<Incoming>) {
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.hear_server_in_test(said, cx)));
    cx.run_until_parked();
}

fn asked(cx: &mut TestAppContext, terminal: &Entity<Terminal>) -> usize {
    cx.update(|cx| terminal.read(cx).written_bytes().iter().filter(|bytes| **bytes == resend()).count())
}

/// The window brought the pane back from a layout that says it was a Thread whose program had spoken.
fn brought_back(cx: &mut TestAppContext, terminal: &Entity<Terminal>) {
    cx.update(|cx| terminal.update(cx, |terminal, _| terminal.expect_thread_again()));
}

fn told_the_key(cx: &mut TestAppContext, terminal: &Entity<Terminal>) {
    cx.update(|cx| terminal.read(cx).sink.hold_key(key()));
}

#[test]
fn the_decision_wants_everything_at_once() {
    use super::early::asks_again_now;
    assert!(asks_again_now(true, true, Some("cursio"), false));
    assert!(!asks_again_now(false, true, Some("cursio"), false), "a pane nobody brought back from a layout is not asked");
    assert!(!asks_again_now(true, false, Some("cursio"), false), "the server has not said the pane runs a Thread that is not over");
    assert!(!asks_again_now(true, true, Some("zsh"), false), "the program is gone and the shell is in front: what is written is typed into a shell");
    assert!(!asks_again_now(true, true, Some("-zsh"), false), "a login shell is a shell");
    assert!(!asks_again_now(true, true, None, false), "nothing is known of what is in front");
    assert!(!asks_again_now(true, true, Some("cursio"), true), "the program has spoken already, and what it said is what it is asked by");
}

#[test]
fn a_window_that_asks_before_it_hears_takes_nothing_until_the_program_begins_again() {
    let mut early = Hearing::default();
    assert!(early.ask_now());
    // The beat that would have made it ask is let go of, and so is the rest of what comes before the beginning.
    assert_eq!(early.hear(&Event::Beat), Next::Skip);
    assert_eq!(early.hear(&Event::Said { text: "x".into(), fresh: false }), Next::Skip);
    assert_eq!(early.hear(&Event::Reset), Next::Take);
    assert_eq!(early.hear(&hello(true)), Next::Take);
    assert_eq!(early.hear(&Event::Beat), Next::Skip);
    assert!(!early.ask_now(), "it was asked, and once is all");
    let mut heard = Hearing::default();
    assert_eq!(heard.hear(&Event::Beat), Next::Ask);
    assert!(!heard.ask_now(), "a window that has heard the program has asked by what it heard");
}

#[gpui_kit::test]
fn a_thread_that_a_layout_brought_back_asks_for_its_rows_when_the_server_says_it_is_one(cx: &mut TestAppContext) {
    let (_session, terminal) = made(cx, 7420);
    brought_back(cx, &terminal);
    told_the_key(cx, &terminal);
    hear(cx, &terminal, vec![info("cursio")]);
    assert_eq!(asked(cx, &terminal), 1, "asked at once, with no beat waited for");
    // What the program says on the way is let go of, and its telling from the first row is the conversation.
    hear(cx, &terminal, vec![said(&Event::Beat), said(&Event::Said { text: "old".into(), fresh: false })]);
    assert!(cx.update(|cx| terminal.read(cx).chat().is_none()), "nothing is taken before the program begins again");
    assert_eq!(asked(cx, &terminal), 1, "and it is not asked a second time for the beat");
    hear(cx, &terminal, vec![said(&Event::Reset), said(&hello(true)), said(&Event::User { text: "look at module 1".into(), queued: false, files: vec![] })]);
    let rows = cx.update(|cx| terminal.read(cx).chat().map(|log| log.describe())).expect("the Thread is made by the telling");
    assert!(rows.iter().any(|row| row == "user: look at module 1"), "the conversation is the one that the program told again: {rows:?}");
    assert!(!rows.iter().any(|row| row.contains("old")), "what came before the beginning is not in it: {rows:?}");
}

#[gpui_kit::test]
fn a_thread_waits_for_the_key_and_for_the_program_to_be_in_front(cx: &mut TestAppContext) {
    let (_session, terminal) = made(cx, 7421);
    brought_back(cx, &terminal);
    hear(cx, &terminal, vec![info("cursio")]);
    assert_eq!(asked(cx, &terminal), 0, "the server has not told that the pane runs a Thread");
    told_the_key(cx, &terminal);
    hear(cx, &terminal, vec![info("zsh")]);
    assert_eq!(asked(cx, &terminal), 0, "the shell is in front: the Thread's program is gone");
    hear(cx, &terminal, vec![info("cursio")]);
    assert_eq!(asked(cx, &terminal), 1, "it asks when both are so, and it was waiting");
    hear(cx, &terminal, vec![info("cursio")]);
    assert_eq!(asked(cx, &terminal), 1, "once");
}

#[gpui_kit::test]
fn a_thread_that_spoke_first_is_not_asked_and_a_pane_nobody_expected_is_left_alone(cx: &mut TestAppContext) {
    let (_session, spoke_first) = made(cx, 7422);
    brought_back(cx, &spoke_first);
    told_the_key(cx, &spoke_first);
    hear(cx, &spoke_first, vec![said(&hello(false))]);
    hear(cx, &spoke_first, vec![info("cursio")]);
    assert_eq!(asked(cx, &spoke_first), 0, "the program began by itself: nothing to ask for");
    let (_other, unexpected) = made(cx, 7423);
    told_the_key(cx, &unexpected);
    hear(cx, &unexpected, vec![info("cursio")]);
    assert_eq!(asked(cx, &unexpected), 0, "a pane that this window began, or one that came by another door, is heard from its first word as it always was");
}
