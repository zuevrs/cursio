//! `Restart agent` in a Thread (`ChatView::restart_agent`): one path for the `/restart` line, the palette's row and the door of the pill of a Thread whose server is gone. A Thread whose
//! server is up tells its engine (`Input::RestartAgent`), which begins the agent again where it is; a Thread whose server is gone, or whose conversation is over, asks the window to begin it
//! again in the pane's place (`ChatEvent::ResumeThread`), which goes back to the session it had, on a new server. No agent runs: the Thread is told what a Thread tells, and what it asks of
//! the window is read where it asks.

use super::edit_and_revert::click_named;
use super::live_line::drawn;
use super::menus_and_slash::{claude_settings, slash_window, write_and_send};
use super::*;
use crate::chat::{Event, How};
use std::cell::RefCell;
use std::rc::Rc;

/// A Thread that has answered once.
fn answered() -> Vec<Event> {
    vec![
        Event::User { text: "fix the build".into(), queued: false, files: Vec::new() },
        Event::Said { text: "Done.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 2 },
    ]
}

/// What a Thread holds when its agent has gone: the engine's word that the program ended, and that the Thread is over.
fn ended() -> Vec<Event> {
    let mut told = answered();
    told.push(Event::Note { text: "the agent ended (exit code 3)".into(), bad: true });
    told.push(Event::Over);
    told
}

/// What the window was asked to do with the Thread: the sessions that `ResumeThread` named, in order (none where the Thread named none: the one it has).
fn listen(cx: &mut TestAppContext, view: &Entity<ChatView>) -> Rc<RefCell<Vec<Option<String>>>> {
    let asked: Rc<RefCell<Vec<Option<String>>>> = Rc::default();
    let log = asked.clone();
    cx.update(|cx| {
        cx.subscribe(view, move |_, event: &ChatEvent, _| {
            if let ChatEvent::ResumeThread(session) = event {
                log.borrow_mut().push(session.clone());
            }
        })
        .detach()
    });
    asked
}

fn restarts_told() -> usize {
    said_so().into_iter().filter(|said| matches!(said, chat::Input::RestartAgent)).count()
}

#[gpui_kit::test]
fn a_typed_restart_tells_the_engine_once_and_leaves_the_field_as_a_sent_message_does(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = slash_window(cx, vec![claude_settings("default")]);
    let asked = listen(cx, &view);
    forget_told();
    cx.update_window(handle, |_, window, cx| {
        write_and_send(&view, "/restart", window, cx);
        assert_eq!(said_so(), [chat::Input::RestartAgent], "the engine is told, and no word of it goes to the agent");
        assert_eq!(view.read(cx).draft(cx), "", "the field is emptied, as a message that was sent empties it");
    })
    .unwrap();
    assert!(asked.borrow().is_empty(), "a Thread whose server is up is begun again by its engine, where it is: {:?}", asked.borrow());
}

#[gpui_kit::test]
fn the_pill_of_a_thread_whose_server_is_gone_has_one_door_that_asks_for_a_new_server_and_the_same_conversation(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, answered());
    let asked = listen(cx, &view);
    let up = drawn(cx, handle, &view, 860.0, 900.0);
    assert!(!up.contains_key("chat-restart-agent"), "a server that is up has no such door: {:?}", up.keys().collect::<Vec<_>>());
    cx.update_window(handle, |_, _, cx| terminal.update(cx, |terminal, _| terminal.lost = true)).unwrap();
    let boxes = drawn(cx, handle, &view, 860.0, 900.0);
    assert!(boxes.contains_key("chat-reconnecting-line") && boxes.contains_key("chat-restart-agent"), "the pill has its one door: {:?}", boxes.keys().collect::<Vec<_>>());
    forget_told();
    cx.update_window(handle, |_, window, cx| click_named(window, cx, "chat-restart-agent")).unwrap();
    cx.run_until_parked();
    assert_eq!(*asked.borrow(), [None::<String>], "the window is asked once to begin the Thread again, going back to the session it has");
    assert!(said_so().is_empty(), "the engine is gone with the server: nothing is told to it: {:?}", said_so());
}

#[gpui_kit::test]
fn a_link_that_is_picked_up_again_has_no_such_door_for_it_comes_back_by_itself(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, answered());
    cx.update_window(handle, |_, _, cx| terminal.update(cx, |terminal, _| terminal.reconnecting = true)).unwrap();
    let boxes = drawn(cx, handle, &view, 860.0, 900.0);
    assert!(boxes.contains_key("chat-reconnecting-line"), "the pill says that the link is on its way back: {:?}", boxes.keys().collect::<Vec<_>>());
    assert!(!boxes.contains_key("chat-restart-agent"), "a restart would end the pane that is on its way back: {:?}", boxes.keys().collect::<Vec<_>>());
}

#[gpui_kit::test]
fn a_press_is_the_engines_where_the_server_is_up_and_the_windows_where_the_conversation_is_over(cx: &mut TestAppContext) {
    // The server is up: the engine begins its agent again.
    {
        let (_guard, handle, _terminal, view) = chat_window(cx, true, answered());
        let asked = listen(cx, &view);
        forget_told();
        cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.restart_agent(cx))).unwrap();
        assert_eq!(restarts_told(), 1, "{:?}", said_so());
        assert!(asked.borrow().is_empty(), "{:?}", asked.borrow());
    }
    // The conversation is over: there is no agent to tell, and the window begins the Thread again in the pane's place.
    {
        let (_guard, handle, _terminal, view) = chat_window(cx, true, ended());
        let asked = listen(cx, &view);
        forget_told();
        cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.restart_agent(cx))).unwrap();
        assert_eq!(*asked.borrow(), [None::<String>]);
        assert_eq!(restarts_told(), 0, "{:?}", said_so());
    }
}
