//! What a person sets on Cursor Agent's own screen is what its Thread shows when it comes back.
//!
//! A person set the mode with Shift+Tab and picked another model and how much it thinks in the screen's menu, pressed `Show Thread`, and the Thread that took the screen's place had
//! everything as it was before: the window asked it for what the pane's LAST Thread had picked, over what the agent said of the session, and Cursor Agent's card had no reader. The window now
//! reads the agent's own folder (`vendors::session_picks_cursor`: the chat's store for the mode and the model of the last message, the config the menu writes for the model that was picked and
//! the parameters of it) and lays what was written after the screen began over the held picks.
//!
//! The agent is a stand-in: its folder is made by the test, in a place of its own that the window is told of (`cursor_live::bases_for_test`), never the person's `~/.cursor`, and what the window
//! would have asked of the Thread is read from `fork_carry::asked_in_test`. No agent runs.

use super::door_tests::{quiet_workspace, tab_of};
use super::fork_carry::asked_in_test;
use super::popover_kit::window;
use super::switch_picks_tests::{asked_for, comes_up, option, pair};
use super::switch_unwritten_tests::{folder, screen_is_up, stand_in, with};
use super::*;
use crate::chat::{Event, Setting};
use crate::cursor_store::Bases;
use crate::sessions::Product;
use crate::testkit::sessions::cursor_live::bases_for_test;
use crate::testkit::vendors::session_picks_fixture::{CursorChat, cursor_base, seconds_ago, seconds_on};
use gpui_kit::TestAppContext;

/// The pane of the screen that goes to a Thread.
const PANE: PaneId = 773;
/// The chat that both forms work in.
const SESSION: &str = "7a1d9b3c-0e5f-4c2a-8d41-5b6c7d8e9f01";

/// Cursor Agent's options for a chat, as its Thread lists them for a model with two parameters.
fn standing(mode: &str, model: &str, effort: &str) -> Vec<Setting> {
    vec![
        option("mode", "mode", mode, &["agent", "plan", "ask"]),
        option("model", "model", model, &["auto", "claude-opus-4-8", "gpt-5.2"]),
        option("thinking", "thought_level", "false", &["true", "false"]),
        option("effort", "thought_level", effort, &["low", "high", "max"]),
    ]
}

/// What the stand-in screen left in the agent's folder.
struct Screen<'a> {
    /// What the pane's last Thread had picked (the pane holds it, `Terminal::carries_picks`), or nothing for a pane that began as a screen.
    held: Option<Vec<Setting>>,
    /// The chat's row and when the store and the last turn were written.
    chat: CursorChat<'a>,
    /// The config the screen's menu writes, and when.
    config: Option<(&'a str, std::time::SystemTime)>,
}

/// The facts of the chat in the store, at `mode` and with `model` as the model of its last message.
fn facts(mode: &str, model: &str) -> String {
    format!(r#"{{"agentId":"{SESSION}","latestRootBlobId":"b1","name":"New Agent","mode":"{mode}","isRunEverything":false,"createdAt":1,"lastUsedModel":"{model}","blobEncryptionKey":"c2VjcmV0"}}"#)
}

/// The screen of Cursor Agent in a window goes to a Thread, whose agent says `answers` of the chat when it is up. None where there is no `sqlite3` to make the store with.
fn screen_to_thread(cx: &mut TestAppContext, label: &str, screen: Screen, answers: Vec<Setting>) -> Option<Vec<(String, String)>> {
    let dir = folder(&format!("cursor-{label}"));
    let root = dir.join("project");
    let base = cursor_base(&format!("cursor-{label}"), &root, SESSION, &screen.chat, screen.config)?;
    let _bases = bases_for_test(Bases::one(&base));
    let _environment = crate::testkit::vendors::forced_effort::pin_environment_in_test(&[]);
    let (_guard, handle, workspace) = {
        let (root, held) = (root.clone(), screen.held.clone());
        window(cx, move |window, cx| {
            let mut ws = quiet_workspace(window, cx);
            ws.config.agents.push(crate::config::AgentConfig { name: Product::Cursor.name().to_string(), command: stand_in(Product::Cursor) });
            tab_of(&mut ws, &[PANE], "work", window, cx);
            ws.active = 0;
            screen_is_up(&ws, PANE, Product::Cursor.key(), &root, cx);
            // The pane began to go back to the chat (from the card, or a Thread that was shown as the screen) and holds what its last Thread had picked.
            ws.panes[&PANE].terminal.update(cx, |terminal, _| {
                terminal.resumes(SESSION.to_string());
                if let Some(held) = held {
                    terminal.carries_picks(Product::Cursor.key(), held);
                }
            });
            ws
        })
    };
    // Show Thread on the screen: a new Thread takes its place, and the agent of it says what it says when it is up.
    asked_in_test();
    let thread = with(cx, handle, &workspace, |ws, window, cx| {
        ws.switch_form_with(PANE, None, false, window, cx);
        ws.tabs[0].focused
    });
    assert_ne!(thread, PANE, "{label}: the Thread takes the place of the screen");
    let said = [Event::Reset, Event::Settings { items: answers }, Event::Hello { who: Product::Cursor.name().into(), cwd: root.to_string_lossy().into_owned(), ready: true, session: Some(SESSION.to_string()) }];
    comes_up(cx, &workspace, handle, thread, &said);
    let asked = asked_for(thread, label);
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(base.parent().unwrap());
    Some(asked)
}

const PICKED: &str = r#"{"version":1,"selectedModel":{"modelId":"gpt-5.2","parameters":[{"id":"effort","value":"max"}]},"modelParameters":{"gpt-5.2":[{"id":"effort","value":"max"}]}}"#;

#[gpui_kit::test]
fn what_the_person_set_on_cursors_screen_is_asked_of_the_thread_that_comes_back_and_not_what_the_thread_had(cx: &mut TestAppContext) {
    // The Thread had the agent mode on Claude with low effort; on the screen the person pressed Shift+Tab to plan, picked the other model in the menu and set its effort to the highest.
    // The agent of the Thread that comes back says its defaults (the worst it can say): the window asks for what the SCREEN left the chat on, the model first.
    let chat = CursorChat { facts: &facts("plan", "claude-opus-4-8"), store_at: seconds_on(120), turn_at: None };
    let screen = Screen { held: Some(standing("agent", "claude-opus-4-8", "low")), chat, config: Some((PICKED, seconds_on(120))) };
    let Some(asked) = screen_to_thread(cx, "changed", screen, standing("agent", "auto", "high")) else { return };
    assert_eq!(asked, [pair("model", "gpt-5.2"), pair("mode", "plan"), pair("effort", "max")]);
}

#[gpui_kit::test]
fn a_screen_that_changed_nothing_leaves_the_thread_what_it_had(cx: &mut TestAppContext) {
    // Nothing was written after the screen began: the Thread's picks are still the person's, and only what the new Thread does not have is asked.
    let chat = CursorChat { facts: &facts("plan", "gpt-5.2"), store_at: seconds_ago(3600), turn_at: Some(seconds_ago(3600)) };
    let screen = Screen { held: Some(standing("agent", "claude-opus-4-8", "low")), chat, config: Some((PICKED, seconds_ago(3600))) };
    let Some(asked) = screen_to_thread(cx, "unchanged", screen, standing("agent", "auto", "high")) else { return };
    assert_eq!(asked, [pair("model", "claude-opus-4-8"), pair("effort", "low")], "the mode is the agent's own already");
}

#[gpui_kit::test]
fn a_pane_that_began_as_a_screen_shows_what_was_done_on_it(cx: &mut TestAppContext) {
    // A pane that began as a screen holds no picks, so the Thread that comes back had only the agent's own answer: that is the bug that was reported.
    let chat = CursorChat { facts: &facts("plan", "claude-opus-4-8"), store_at: seconds_on(120), turn_at: None };
    let screen = Screen { held: None, chat, config: Some((PICKED, seconds_on(120))) };
    let Some(asked) = screen_to_thread(cx, "began-as-screen", screen, standing("agent", "auto", "high")) else { return };
    assert_eq!(asked.first(), Some(&pair("model", "gpt-5.2")), "the model is asked for first");
    let mut rest: Vec<_> = asked[1..].to_vec();
    rest.sort();
    assert_eq!(rest, [pair("effort", "max"), pair("mode", "plan")], "{asked:?}");
}

#[gpui_kit::test]
fn what_the_agent_already_says_of_the_loaded_chat_is_not_asked_again(cx: &mut TestAppContext) {
    // The agent's own answer is the chat as it stands: the screen's picks and the answer agree, so nothing is asked of the Thread.
    let chat = CursorChat { facts: &facts("plan", "claude-opus-4-8"), store_at: seconds_on(120), turn_at: None };
    let screen = Screen { held: Some(standing("agent", "claude-opus-4-8", "low")), chat, config: Some((PICKED, seconds_on(120))) };
    let Some(asked) = screen_to_thread(cx, "agrees", screen, standing("plan", "gpt-5.2", "max")) else { return };
    assert_eq!(asked, [], "the Thread already shows what the screen left");
}
