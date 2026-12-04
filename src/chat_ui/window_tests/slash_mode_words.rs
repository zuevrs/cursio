//! `/ask` of Cursor Agent (b2396) and `/agents` of OpenCode (b2397), typed in a Thread of the agent. Both are words for a mode of the agent's own mode menu, so the window sets
//! the mode as the chip does (the agent is told `session/set_mode` or its config option, by what it said it has: `tell` of `Input::Set`), says so in a quiet note, and never
//! says the typed word to the model. No agent runs: the Thread is told by hand, and what the window says to its agent is read from `said_so`.

use super::*;
use crate::chat::Input;
use crate::testkit::chat_options::fixtures;

/// The settings that a handshake of the agent gave, with the mode set to `mode` as the agent says it after it was switched.
fn settings(handshake: serde_json::Value, mode: &str) -> Event {
    let mut items = fixtures::learned(&handshake);
    for item in items.iter_mut().filter(|item| item.id == "mode") {
        item.current = mode.into();
    }
    Event::Settings { items }
}

/// The Thread of `who`, as the program of the pane tells it, with its settings and one turn in it.
fn thread_of(cx: &mut TestAppContext, who: &str, settings: Event) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>) {
    let mut events = vec![Event::Hello { who: who.into(), cwd: "/w".into(), ready: true, session: Some("s-1".into()) }, settings];
    events.extend(one_turn());
    slash_window(cx, events)
}

#[gpui_kit::test]
fn ask_switches_the_mode_of_cursor_agent_both_ways_and_says_so_and_is_never_said_to_the_model(cx: &mut TestAppContext) {
    let cursor = |mode: &str| settings(fixtures::cursor_select(), mode);
    let (_guard, handle, terminal, view) = thread_of(cx, "Cursor Agent", cursor("agent"));
    forget_told();
    cx.update_window(handle, |_, window, cx| {
        write_and_send(&view, "/ask", window, cx);
        assert_eq!(said_so(), [Input::Set { id: "mode".into(), value: "ask".into() }], "the mode is switched and no word of it is said");
        assert_eq!(view.read(cx).draft(cx), "", "the field is emptied, as a message that was sent empties it");
        // The agent has said that it is in ask mode now: the same word goes back to the mode that it came from.
        terminal.update(cx, |terminal, cx| terminal.hears(&[cursor("ask")], cx));
        write_and_send(&view, "/ask", window, cx);
        assert_eq!(said_so()[1], Input::Set { id: "mode".into(), value: "agent".into() });
        assert_eq!(quiet_notes(&terminal, cx), ["Ask mode on.", "Ask mode off."]);
        // With words after it, ask mode is on and the words wait in the field to be said, as `/plan add a retry` does.
        terminal.update(cx, |terminal, cx| terminal.hears(&[cursor("agent")], cx));
        write_and_send(&view, "/ask what does main do?", window, cx);
        assert_eq!(said_so()[2], Input::Set { id: "mode".into(), value: "ask".into() });
        assert_eq!(view.read(cx).draft(cx), "what does main do?");
        assert_eq!(said_so().len(), 3, "no word of the three was said to the model: {:?}", said_so());
    })
    .unwrap();
}

#[gpui_kit::test]
fn agents_of_opencode_sets_the_mode_that_the_words_name_and_lists_the_modes_where_they_name_none(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = thread_of(cx, "OpenCode", settings(fixtures::opencode(), "build"));
    forget_told();
    cx.update_window(handle, |_, window, cx| {
        write_and_send(&view, "/agents plan", window, cx);
        assert_eq!(said_so(), [Input::Set { id: "mode".into(), value: "plan".into() }], "the mode is switched as `/mode plan` does, and no word of it is said");
        assert_eq!(view.read(cx).draft(cx), "", "the field is emptied, as a message that was sent empties it");
        let notes = quiet_notes(&terminal, cx);
        assert!(notes.len() == 1 && notes[0].contains("plan"), "the Thread says so: {notes:?}");
        // With no words the modes are listed, after the word as the person wrote it, and the pick that is chosen is set in the same way.
        forget_told();
        write_and_send(&view, "/agents", window, cx);
        assert_eq!(view.read(cx).draft(cx), "/agents ", "the list is of the word that was typed, not of the window's name for it");
        let rows = view.read(cx).offers().expect("the modes are listed").0;
        let plan = rows.iter().position(|row| row.to_lowercase().contains("plan")).expect("plan is one of them");
        view.update(cx, |view, cx| view.offer_accept(Some(plan), window, cx));
        assert_eq!(said_so(), [Input::Set { id: "mode".into(), value: "plan".into() }]);
    })
    .unwrap();
}
