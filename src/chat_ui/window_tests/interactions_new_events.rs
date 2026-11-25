//! The window's half of the third pass of the audit of the Thread's states against the events that reach it: what is being typed survives each thing that the program of the pane tells
//! the window now and did not tell it when the audit last ran (a message that waits for room, the agent that signs itself in, the sign-in that goes on at the terminal, a list of models that
//! was cut, what the agent's own helpers do, the words that were said before the agent was up, what the agent can read of its helpers). No agent runs: the Thread is told by hand.

use super::*;
use crate::chat::{Event, WorkWait};

#[gpui_kit::test]
fn what_is_being_typed_survives_each_thing_that_the_program_of_the_pane_tells_now_and_did_not_tell_before(cx: &mut TestAppContext) {
    let said = vec![Event::User { text: "fix the build".into(), queued: false, files: Vec::new() }, Event::Started, Event::Working { doing: None, secs: 0 }];
    let (_guard, handle, terminal, view) = chat_window(cx, true, said);
    let words = "words that are not sent yet";
    let happens: Vec<(&str, Vec<Event>)> = vec![
        ("a message waits for room", vec![Event::User { text: "write the notes".into(), queued: true, files: Vec::new() }, Event::WorkWait { wait: Some(WorkWait { working: 2, limit: 2 }) }]),
        ("the wait for room moves", vec![Event::WorkWait { wait: Some(WorkWait { working: 3, limit: 2 }) }]),
        ("the wait for room is over", vec![Event::WorkWait { wait: None }]),
        ("the agent signs itself in", vec![Event::SignInByAgent { on: true, escape: true }]),
        ("the sign-in goes on at the terminal", vec![Event::SignInByAgent { on: false, escape: false }, Event::Login { on: true }]),
        ("the sign-in at the terminal ends", vec![Event::Login { on: false }]),
        ("the list of models is cut", vec![Event::ModelsCut { offered: 40, held: 20 }]),
        ("the agent can read what its helpers said", vec![Event::ReadsHelpers { can: true }]),
        ("what the agent's own helpers do is told", vec![Event::OwnRunning { items: Vec::new() }]),
        ("words that were said before the agent was up are told", vec![Event::Early { text: "first words".into() }]),
        ("the program ends while a message waits for room", vec![Event::WorkWait { wait: Some(WorkWait { working: 2, limit: 2 }) }, Event::Over]),
    ];
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| view.composer.update(cx, |input, cx| input.set_value(words, window, cx)));
        for (what, events) in happens {
            terminal.update(cx, |terminal, cx| terminal.hears(&events, cx));
            view.update(cx, |view, cx| {
                view.sync(cx);
                view.ask_sync(window, cx);
            });
            window.render_frame(cx);
            assert_eq!(view.read(cx).draft(cx), words, "{what}: the words that were typed are still in the field");
        }
    })
    .unwrap();
}
