//! The chip `Agents N` of a Thread whose helpers are all over and well: the Thread says how each of them ended in a row of its own (`opencode is done: ...`, with the result a press away), so
//! the chip that counts them says it a second time and is gone. It stays where it is the way to something: a helper at work, one that failed, one whose end the Thread does not say, and
//! while its card is open. What is read is the chip that the row plans and where the window put its named boxes; no look is pinned. No agent runs: the window is told the panes by hand.

use super::composer_and_bar::frames_of;
use super::edit_and_revert::click_named;
use super::follow_and_line::hear;
use super::foot_ask_opens::{listen, say, size_to};
use super::*;
use crate::family::Kin;
use crate::rail::Look;
use crate::wire::AgentState;

const AGENTS: &str = "chat-foot-chip-agents";

fn kin(pane: u32, name: &str, look: Look) -> Kin {
    Kin { pane, name: name.into(), look, said: Some("Settings page written".into()), offers: None, how: None, mark: None, held: None }
}

/// The row of the Thread that says how a helper ended well.
fn ended(pane: u32, name: &str) -> Event {
    Event::Report { pane, name: name.into(), state: AgentState::Done, said: "Settings page written".into() }
}

fn chip(view: &Entity<ChatView>, cx: &App) -> Option<String> {
    view.read(cx).agents_chip(cx).map(|(words, _)| words)
}

#[gpui_kit::test]
fn a_helper_that_is_over_and_well_leaves_no_chip_once_the_thread_says_how_it_ended(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    let told = cx
        .update_window(handle, |_, window, cx| {
            let told = listen(&view, cx);
            size_to(window, cx, 900.0);
            say(&told, vec![kin(4, "builder", Look::Working)]);
            let at_work = frames_of(window, cx);
            assert!(at_work.contains_key(AGENTS) && chip(&view, cx).as_deref() == Some("Agents 1"), "a helper at work is the chip's to say: {:?}", names_with(&at_work, "chat-foot"));
            say(&told, vec![kin(4, "builder", Look::Done)]);
            let over = frames_of(window, cx);
            assert!(over.contains_key(AGENTS), "it is over, but the Thread has not said how it ended: the chip is the way to what it said: {:?}", names_with(&over, "chat-foot"));
            told
        })
        .unwrap();
    hear(cx, handle, &terminal, &view, vec![ended(4, "builder")]);
    cx.update_window(handle, |_, window, cx| {
        let said = frames_of(window, cx);
        assert!(!said.contains_key(AGENTS) && chip(&view, cx).is_none(), "the Thread says how it ended, and the chip would say it again: {:?}", names_with(&said, "chat-foot"));
        // What is not over and well brings it back.
        say(&told, vec![kin(4, "builder", Look::Done), kin(5, "scout", Look::Working)]);
        assert_eq!(chip(&view, cx).as_deref(), Some("Agents 2"), "a second helper at work");
        say(&told, vec![kin(4, "builder", Look::Done), kin(5, "fixer", Look::Error)]);
        assert_eq!(chip(&view, cx).as_deref(), Some("Agents 2"), "a helper that failed");
        say(&told, vec![kin(4, "builder", Look::Done), kin(5, "scout", Look::Done)]);
        assert_eq!(chip(&view, cx).as_deref(), Some("Agents 2"), "a second helper that is over, whose end the Thread has not said");
    })
    .unwrap();
    hear(cx, handle, &terminal, &view, vec![ended(5, "scout")]);
    cx.update_window(handle, |_, window, cx| {
        let both = frames_of(window, cx);
        assert!(!both.contains_key(AGENTS) && chip(&view, cx).is_none(), "both are said in the Thread: {:?}", names_with(&both, "chat-foot"));
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_chip_stays_under_its_card_while_it_is_open_and_goes_when_the_card_is_shut(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    cx.update_window(handle, |_, window, cx| {
        let told = listen(&view, cx);
        size_to(window, cx, 900.0);
        say(&told, vec![kin(4, "builder", Look::Working)]);
        let _ = frames_of(window, cx);
        click_named(window, cx, AGENTS);
        let open = frames_of(window, cx);
        assert_eq!(view.read(cx).foot_open(), Some(AGENTS), "a press on the chip opens its card");
        assert!(open.contains_key("chat-foot-card"), "the card stands: {:?}", names_with(&open, "chat-foot"));
        // The helper ends well and the Thread says so, with the card open.
        say(&told, vec![kin(4, "builder", Look::Done)]);
    })
    .unwrap();
    hear(cx, handle, &terminal, &view, vec![ended(4, "builder")]);
    cx.update_window(handle, |_, window, cx| {
        let still = frames_of(window, cx);
        assert!(still.contains_key(AGENTS) && still.contains_key("chat-foot-card"), "the card is not shut under the person's eyes by the end of the last helper: {:?}", names_with(&still, "chat-foot"));
        click_named(window, cx, "chat-family-pill");
        let shut = frames_of(window, cx);
        assert_eq!(view.read(cx).foot_open(), None, "a press on the head of the card shuts it");
        assert!(!shut.contains_key(AGENTS) && !shut.contains_key("chat-foot-card"), "shut, nothing of the helpers is left in the row: {:?}", names_with(&shut, "chat-foot"));
    })
    .unwrap();
}
