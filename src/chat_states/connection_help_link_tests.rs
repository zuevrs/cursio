//! `Get help` on the card of a Thread whose start failed (`States::failed`): it is drawn where the failure is one that connection help is about, a press asks the window to open the sheet
//! (`Way::GetHelp`) and sends nothing, and a Thread that is up and answering has no such word. The notes are strings; no agent is run.

use super::window_tests::{Room, click, room, room_of, spots};
use crate::chat::Event;
use super::*;
use gpui_kit::TestAppContext;
use std::cell::RefCell;
use std::rc::Rc;

const ID: &str = "00000000-0000-4000-8000-00000000e216";
const SILENT: &str = "the agent did not answer when Cursio started it: does it speak the Agent Client Protocol?";

/// A Thread of `who` whose program was never there: the pane was started to run it, said nothing, and the shell says 127.
fn not_installed(cx: &mut TestAppContext, who: &str) -> Room {
    let room = room_of(cx, true, Vec::new());
    cx.update(|cx| {
        room.terminal.update(cx, |terminal, cx| {
            terminal.started_as(&format!("\"$CURSIO_BIN\" acp --name \"{who}\" -- /nonexistent/agent-acp"));
            terminal.command_over(Some(127), cx);
        })
    });
    room
}

/// A Thread that was asked for a session and whose agent said `said` instead of opening it.
fn failed_start(cx: &mut TestAppContext, said: &str) -> Room {
    room_of(
        cx,
        true,
        vec![
            Event::Reset,
            Event::Hello { who: "Claude Code".into(), cwd: "/w".into(), ready: false, session: Some(ID.into()) },
            Event::Note { text: said.into(), bad: true },
            Event::Over,
        ],
    )
}

fn asked_of(cx: &mut TestAppContext, room: &Room) -> Rc<RefCell<Vec<Way>>> {
    let asked: Rc<RefCell<Vec<Way>>> = Rc::default();
    cx.update(|cx| {
        let asked = asked.clone();
        cx.subscribe(&room.states, move |_, way: &Way, _| asked.borrow_mut().push(way.clone())).detach();
    });
    asked
}

#[gpui_kit::test]
fn the_card_of_a_program_that_is_not_there_has_get_help_and_a_press_asks_the_window_and_nothing_else(cx: &mut TestAppContext) {
    let room = not_installed(cx, "Claude Code");
    let seen = spots(cx, room.handle);
    assert!(seen.contains_key("chat-state-card"), "{seen:?}");
    assert!(seen.contains_key("chat-state-help"), "the way to the help is on the card: {seen:?}");
    let asked = asked_of(cx, &room);
    click(cx, room.handle, "chat-state-help");
    assert_eq!(*asked.borrow(), vec![Way::GetHelp], "the press asks the window to open the sheet and does nothing else");
}

#[gpui_kit::test]
fn the_card_of_a_start_that_took_too_long_has_get_help_too(cx: &mut TestAppContext) {
    let room = failed_start(cx, SILENT);
    let seen = spots(cx, room.handle);
    assert!(seen.contains_key("chat-state-card"), "{seen:?}");
    assert!(seen.contains_key("chat-state-help"), "{seen:?}");
    // The word is quiet, beside the others and not among the buttons: the ways that the card had are as they were.
    for name in ["chat-state-retry"] {
        assert!(seen.contains_key(name), "{name} is still there: {seen:?}");
    }
}

#[gpui_kit::test]
fn a_thread_that_is_up_has_no_get_help_on_it(cx: &mut TestAppContext) {
    let room = room(cx, true, "/w", Vec::new());
    let seen = spots(cx, room.handle);
    for name in ["chat-state-help", "chat-ended-help"] {
        assert!(!seen.contains_key(name), "{name} is drawn on a Thread that works: {seen:?}");
    }
}
