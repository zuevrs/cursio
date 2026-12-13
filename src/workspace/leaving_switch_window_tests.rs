//! A switch of agent that would end what the old agent left running asks first (b2080), the window's side of it. The Thread in a pane goes on with another agent in
//! the same pane (`pick_agent_with`); where the old agent left programs running those end with it, and the card of the Thread (`chat_ui/leaving.rs`) says so first with
//! `Keep Claude Code` and `Switch anyway`. Where nothing was left the switch goes at once, as it always did. Nothing is started: the catalogue is the test's own and
//! the Thread is told what a session would tell it.

use super::limit_continue_window_tests::{Scene, THREE, at_its_limit, controls, no_accounts, settle, thread_now};
use super::popover_kit::click;
use crate::chat::{Event, Item};
use crate::chat_ui::{ChatEvent, ChatView};
use crate::running::{Left, StopState};
use gpui_kit::{Entity, TestAppContext};

/// The Thread in the focused pane of the first tab.
fn thread_of_the_tab(scene: &Scene, cx: &gpui_kit::App) -> Entity<ChatView> {
    let ws = scene.ws.read(cx);
    ws.panes[&ws.tabs[0].focused].chat.clone().expect("the pane shows a Thread")
}

/// The Thread of the pane asks the window what its menu of agents asks.
fn ask(cx: &mut TestAppContext, scene: &Scene, event: ChatEvent) {
    let chat = cx.update(|cx| thread_of_the_tab(scene, cx));
    cx.update(|cx| chat.update(cx, |_, cx| cx.emit(event)));
    settle(cx, scene.handle);
    settle(cx, scene.handle);
}

/// The catalogue's own id of the agent called `name`.
fn id_of(cx: &mut TestAppContext, scene: &Scene, name: &str) -> String {
    cx.update(|cx| {
        let merged = crate::catalogue::merged(&scene.ws.read(cx).config);
        merged.entries.iter().find(|entry| entry.name == name).map(|entry| entry.id.clone()).unwrap_or_else(|| panic!("{name} is in the catalogue"))
    })
}

/// The agent leaves a dev server and a watcher running, as the program of the pane tells it.
fn leave_programs(cx: &mut TestAppContext, scene: &Scene) {
    let left = vec![
        Left { pid: 4101, name: "npm run dev".into(), folder: Some("/work/web".into()), since: 0, tail: Vec::new(), stop: StopState::Running },
        Left { pid: 4102, name: "tsc --watch".into(), folder: None, since: 0, tail: Vec::new(), stop: StopState::Running },
    ];
    cx.update(|cx| {
        let ws = scene.ws.read(cx);
        let terminal = ws.panes[&ws.tabs[0].focused].terminal.clone();
        terminal.update(cx, |terminal, cx| terminal.hears(&[Event::Running { items: left }], cx));
    });
    settle(cx, scene.handle);
}

/// Who the Thread of the focused pane is with, and how many panes the window has.
fn who_and_panes(cx: &mut TestAppContext, scene: &Scene) -> (String, usize) {
    cx.update(|cx| {
        let ws = scene.ws.read(cx);
        let pane = &ws.panes[&ws.tabs[0].focused];
        (pane.terminal.read(cx).chat().map(|log| log.who.clone()).unwrap_or_default(), ws.panes.len())
    })
}

fn continued_with_codex(rows: &[Item]) -> bool {
    rows.iter().any(|item| matches!(item, Item::Note { text, bad: false } if text.starts_with("Continued with Codex")))
}

#[gpui_kit::test]
fn a_switch_that_would_end_programs_waits_for_the_card_and_keep_leaves_the_thread_as_it_is(cx: &mut TestAppContext) {
    let _store = no_accounts("leaving-keep");
    let scene = at_its_limit(cx, "leaving-keep", "Claude Code", &THREE, false, true);
    leave_programs(cx, &scene);
    let codex = id_of(cx, &scene, "Codex");
    ask(cx, &scene, ChatEvent::PickAgent { id: codex, alt: false });

    let (_, rows) = thread_now(cx, &scene);
    assert!(!continued_with_codex(&rows), "the switch waits: {rows:?}");
    assert_eq!(who_and_panes(cx, &scene), ("Claude Code".to_string(), 1), "the Thread is Claude's still, in its own pane");
    let seen = controls(cx, &scene);
    assert!(seen.contains("chat-leaving-switch:") && seen.contains("chat-leaving-keep:"), "the card stands with its two buttons:\n{seen}");
    assert!(!seen.contains("chat-tray:"), "the card does not open the list of the same programs beside it:\n{seen}");

    click(cx, scene.handle, "chat-leaving", "chat-leaving-keep");
    settle(cx, scene.handle);
    let (_, rows) = thread_now(cx, &scene);
    assert!(!continued_with_codex(&rows), "keeping the agent is not a switch: {rows:?}");
    assert_eq!(who_and_panes(cx, &scene), ("Claude Code".to_string(), 1));
    let seen = controls(cx, &scene);
    // Mended to the new fact: this Thread is at its limit, so the card of the way out of that failed turn is the one that stands over the field once the card of the leave is gone; what runs
    // is a chip in the row under it, and its list is shut, as it is until the person opens it.
    assert!(!seen.contains("chat-leaving-switch:") && seen.contains("chat-error-card:"), "the card is gone and the card of the failed turn is back:\n{seen}");
    assert!(seen.contains("chat-foot-chip-running:") && !seen.contains("chat-tray:"), "the programs keep their chip under the card of the failed turn, with the list shut:\n{seen}");
}

#[gpui_kit::test]
fn switch_anyway_goes_on_in_the_same_pane_with_the_old_messages_above_the_note(cx: &mut TestAppContext) {
    let _store = no_accounts("leaving-anyway");
    let scene = at_its_limit(cx, "leaving-anyway", "Claude Code", &THREE, false, true);
    leave_programs(cx, &scene);
    let codex = id_of(cx, &scene, "Codex");
    ask(cx, &scene, ChatEvent::PickAgent { id: codex, alt: false });
    assert!(controls(cx, &scene).contains("chat-leaving-switch:"), "the card stands");

    click(cx, scene.handle, "chat-leaving", "chat-leaving-switch");
    // The brief is made away from the window and the pane is given the new agent when it is there.
    settle(cx, scene.handle);
    settle(cx, scene.handle);
    let (_, rows) = thread_now(cx, &scene);
    let first = rows.iter().position(|item| matches!(item, Item::User { text, .. } if text == "Now the tests"));
    let note = rows.iter().position(|item| matches!(item, Item::Note { text, bad: false } if text.starts_with("Continued with Codex")));
    assert!(first.is_some() && note.is_some() && first < note, "the old messages are above the note that says where the Thread went on: {rows:?}");
    assert_eq!(who_and_panes(cx, &scene).1, 1, "in the pane it was in: no pane and no tab is added");
    assert!(!controls(cx, &scene).contains("chat-leaving"), "the card does not outlive the Thread it was for");
}

#[gpui_kit::test]
fn a_switch_with_nothing_left_running_goes_at_once(cx: &mut TestAppContext) {
    let _store = no_accounts("leaving-none");
    let scene = at_its_limit(cx, "leaving-none", "Claude Code", &THREE, false, true);
    let codex = id_of(cx, &scene, "Codex");
    ask(cx, &scene, ChatEvent::PickAgent { id: codex, alt: false });
    let (_, rows) = thread_now(cx, &scene);
    assert!(continued_with_codex(&rows), "nothing was left running, so nothing is asked: {rows:?}");
    assert!(!controls(cx, &scene).contains("chat-leaving"), "and no card was ever drawn");
}

#[gpui_kit::test]
fn a_switch_asked_through_the_models_tab_waits_too_and_goes_on_with_the_model_it_was_asked_with(cx: &mut TestAppContext) {
    let _store = no_accounts("leaving-model-tab");
    let scene = at_its_limit(cx, "leaving-model-tab", "Claude Code", &THREE, false, true);
    leave_programs(cx, &scene);
    let codex = id_of(cx, &scene, "Codex");
    ask(cx, &scene, ChatEvent::PickAgentModel { id: codex, model: None, alt: false });
    let (_, rows) = thread_now(cx, &scene);
    assert!(!continued_with_codex(&rows), "a row of another agent's tab is a switch as the list's row is: {rows:?}");
    assert!(controls(cx, &scene).contains("chat-leaving-switch:"));
    click(cx, scene.handle, "chat-leaving", "chat-leaving-switch");
    settle(cx, scene.handle);
    settle(cx, scene.handle);
    let (_, rows) = thread_now(cx, &scene);
    assert!(continued_with_codex(&rows), "the same switch, by the same door: {rows:?}");
}
