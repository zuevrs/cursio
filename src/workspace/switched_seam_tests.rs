//! The note of a switch is saved with the Thread (`build87_thread_first_next`, t3). A Thread that went on with another agent in its own pane has, above
//! the new agent's first message (the pointer to the brief), the quiet note `Continued with Beta · Summary`: it is what makes that message a small
//! card and not a long box of words. The window put that note itself, and the new agent's session, which is all that a window that is closed and
//! opened again is told, has only the pointer. So the note goes with the saved Thread (`SavedAgent.seam`, one field) and is put back above the
//! pointer when the session is told again. A file that has none (an old one, or a Thread that was never switched) restores as it did.

use super::door_tests::quiet_workspace;
use super::first_thread_tests::{Scene, first_terminal, opened};
use super::popover_kit::window;
use super::*;
use crate::chat::{Event as Said, Item};
use crate::config::NewTabOpens;
use crate::handoff::{self, Where};
use gpui_kit::TestAppContext;

const SEAM: &str = "Continued with Beta \u{b7} Summary";

fn pointer() -> String {
    handoff::first_prompt("Alpha", "/work/app", Where::File(Path::new("/data/handoffs/alpha-to-beta.md")))
}

/// What the new session tells a window that opens, from its beginning: its first message is the pointer, then the agent's answer to it.
fn told_by_the_session() -> Vec<Said> {
    vec![
        Said::Reset,
        Said::Hello { who: "Beta".to_string(), cwd: String::new(), ready: true, session: None },
        Said::User { text: pointer(), queued: false, files: Vec::new() },
        Said::Said { text: "Carrying on.".to_string(), fresh: true },
    ]
}

/// The layout that a window saved with one Thread in it, whose agent is Beta; `extra` is what else its record says. It is a Thread that can be brought back: the session it
/// was in and the line of its own program, which is there. (A record with neither, as these tests had it, is since `build288_restart_tells_the_truth` the card of a Thread that
/// could not be opened, and no session is told for it.)
fn saved(extra: serde_json::Value) -> State {
    let mut agent = serde_json::json!({
        "agent": "Beta",
        "chat": true,
        "seen_at": 5,
        "session": "seam-session-1",
        "command": "\"$CURSIO_BIN\" acp --name \"Beta\" -- /bin/sh"
    });
    if let (Some(into), Some(more)) = (agent.as_object_mut(), extra.as_object()) {
        into.extend(more.clone());
    }
    let text = serde_json::json!({
        "server_id": 4_000_000_021_u64,
        "active": 0,
        "tabs": [{ "root": { "leaf": { "pane": 1, "cwd": null } }, "focused": 1, "name": "work", "agents": { "1": agent } }]
    })
    .to_string();
    serde_json::from_str(&text).expect("a layout this build reads")
}

/// A window that restores `state`, whose Thread is then told what its session says.
fn restored(cx: &mut TestAppContext, state: State) -> Scene {
    let scene = window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.config.builtin_agents = Some(false);
        ws.persist = true;
        ws.restore(&state, window, cx);
        ws.save_task = None;
        ws.persist = false;
        ws
    });
    let terminal = first_terminal(&scene.2, cx);
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.hears(&told_by_the_session(), cx)));
    scene
}

fn items_of(workspace: &Entity<Workspace>, cx: &mut TestAppContext) -> Vec<Item> {
    cx.update(|cx| {
        let ws = workspace.read(cx);
        ws.panes[&ws.tabs[0].focused].terminal.read(cx).chat().expect("a Thread").items.clone()
    })
}

/// The place of the pointer among the items.
fn pointer_at(items: &[Item]) -> usize {
    items.iter().position(|item| matches!(item, Item::User { text, .. } if handoff::carried_from(text).is_some())).expect("the pointer is there")
}

/// What the layout says of the one agent of the window's one tab, as it is written to `state.json`.
fn saved_agent_of(workspace: &Entity<Workspace>, cx: &mut TestAppContext) -> serde_json::Value {
    let state = cx.update(|cx| serde_json::to_value(workspace.read(cx).state(cx)).expect("the layout is written as json"));
    let agents = state["tabs"][0]["agents"].as_object().cloned().unwrap_or_default();
    agents.into_iter().next().map(|(_, saved)| saved).expect("the Thread's agent is saved with the tab")
}

#[gpui_kit::test]
fn a_thread_that_went_on_with_another_agent_is_saved_with_the_note_of_its_switch(cx: &mut TestAppContext) {
    let (_guard, _handle, workspace) = opened(cx, Some(NewTabOpens::Thread), &[("Alpha", crate::testkit::PROGRAM_HERE), ("Beta", crate::testkit::PROGRAM_HERE)]);
    let terminal = first_terminal(&workspace, cx);
    let told = told_by_the_session();
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| {
            terminal.hears(&told[..2], cx);
            // What the window puts when it goes on in the pane (`replace_chat_in_pane`), before the new agent is told its first message.
            terminal.chat_put(Item::Note { text: SEAM.to_string(), bad: false }, cx);
            terminal.hears(&told[2..], cx);
        });
    });
    let saved = saved_agent_of(&workspace, cx);
    assert_eq!(saved["seam"], SEAM, "the note of the switch goes with the Thread: {saved}");
}

#[gpui_kit::test]
fn a_thread_that_never_went_on_with_another_agent_saves_no_seam(cx: &mut TestAppContext) {
    let (_guard, _handle, workspace) = opened(cx, Some(NewTabOpens::Thread), &[("Alpha", crate::testkit::PROGRAM_HERE), ("Beta", crate::testkit::PROGRAM_HERE)]);
    let terminal = first_terminal(&workspace, cx);
    // A person's own message that reads as the pointer, in a Thread that was begun here: no note stands ahead of it, nothing was switched.
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.hears(&told_by_the_session(), cx)));
    let saved = saved_agent_of(&workspace, cx);
    assert!(saved.get("seam").is_none_or(serde_json::Value::is_null), "nothing is invented for a session that never had a seam: {saved}");
}

#[gpui_kit::test]
fn a_saved_seam_is_put_back_above_the_pointer_when_the_session_is_told_again(cx: &mut TestAppContext) {
    let (_guard, _handle, workspace) = restored(cx, saved(serde_json::json!({ "seam": SEAM })));
    let items = items_of(&workspace, cx);
    let at = pointer_at(&items);
    assert!(at > 0 && matches!(&items[at - 1], Item::Note { text, bad: false } if text == SEAM), "the divider is above the card, where it was: {items:?}");
    assert_eq!(items.len(), 3, "and nothing else was made up: the note, the pointer, the answer: {items:?}");
}

#[gpui_kit::test]
fn a_layout_with_no_seam_restores_the_pointer_as_it_did(cx: &mut TestAppContext) {
    let (_guard, _handle, workspace) = restored(cx, saved(serde_json::json!({})));
    let items = items_of(&workspace, cx);
    assert_eq!(pointer_at(&items), 0, "the pointer is the first row, as a session that is told alone has it: {items:?}");
    assert!(!items.iter().any(|item| matches!(item, Item::Note { .. })), "no note is made up: {items:?}");
}

#[gpui_kit::test]
fn a_seam_is_put_back_again_when_the_session_is_told_again_a_second_time(cx: &mut TestAppContext) {
    // A window that attaches to a pane that is still there asks for all of it again (`Next::Ask`), and the agent that loads a session says it from its
    // beginning each time: the note is put above the pointer each time.
    let (_guard, _handle, workspace) = restored(cx, saved(serde_json::json!({ "seam": SEAM })));
    let terminal = first_terminal(&workspace, cx);
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.hears(&told_by_the_session(), cx)));
    let items = items_of(&workspace, cx);
    assert_eq!(items.iter().filter(|item| matches!(item, Item::Note { text, .. } if text == SEAM)).count(), 1, "one note: {items:?}");
    let at = pointer_at(&items);
    assert!(at > 0 && matches!(&items[at - 1], Item::Note { text, bad: false } if text == SEAM), "{items:?}");
}
