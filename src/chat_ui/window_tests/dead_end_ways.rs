//! The two buttons that the card of a start that went wrong has besides `Try again` (b2231, b2232) reach the window as what they mean: `New Thread` for a session that the
//! agent no longer has asks for a new Thread in the pane (`ChatEvent::NewChat`, the way `/new` goes), and `Open Agents` for a program that is too old for Cursio asks for the Agents
//! page of Settings (`ChatEvent::PickAgent` of the last line of the list of agents, which the window already turns into that page). No agent runs: the window is told by hand what
//! the engine said of the start.

use super::edit_and_revert::{click_named, drawn_at};
use super::*;
use crate::chat::Event;

/// What the view asked of its window after a press on `button` of the card of a Thread that was asked for the session `old-1` and did not open because the agent `said` it, by short names.
fn pressed(cx: &mut TestAppContext, said: &str, button: &str) -> Vec<String> {
    let told = vec![
        Event::Reset,
        Event::Hello { who: "Claude".into(), cwd: "/w".into(), ready: false, session: Some("old-1".into()) },
        Event::Note { text: said.into(), bad: true },
        Event::Over,
    ];
    let (_guard, handle, _terminal, view) = chat_window(cx, true, told);
    let heard: std::rc::Rc<std::cell::RefCell<Vec<String>>> = Default::default();
    let listening = heard.clone();
    cx.update(|cx| {
        cx.subscribe(&view, move |_, event: &ChatEvent, _| {
            let name = match event {
                ChatEvent::NewChat => "new".to_string(),
                ChatEvent::PickAgent { id, alt } => format!("agent {id} alt={alt}"),
                _ => "other".to_string(),
            };
            listening.borrow_mut().push(name);
        })
        .detach()
    });
    handle
        .update(cx, |_, window, cx| {
            let boxes = drawn_at(window, cx, 700.0);
            assert!(boxes.contains_key(button), "{button} is drawn on the card for what the agent said ({said}): {:?}", boxes.keys().filter(|name| name.starts_with("chat-state")).collect::<Vec<_>>());
            click_named(window, cx, button);
        })
        .unwrap();
    cx.run_until_parked();
    heard.borrow().clone()
}

#[gpui_kit::test]
fn new_thread_on_the_card_of_a_session_that_is_gone_asks_for_a_new_thread_in_the_pane(cx: &mut TestAppContext) {
    assert_eq!(pressed(cx, "no session: Resource not found", "chat-state-new-thread"), ["new"]);
}

#[gpui_kit::test]
fn open_agents_on_the_card_of_a_program_too_old_for_cursio_asks_for_the_agents_page(cx: &mut TestAppContext) {
    let said = "the agent speaks version 2 of the Agent Client Protocol; Cursio speaks 1";
    assert_eq!(pressed(cx, said, "chat-state-open-agents"), [format!("agent {} alt=false", crate::chat_ui::agent_list::ADD_AGENT)]);
}
