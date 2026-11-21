//! The head of a pane that holds Antigravity. Its card says that it tells Cursio how it is by itself over its own protocol, and no hooks of Cursio's were known, so the head of a pane of its terminal
//! program (`agy`) said `Can't see its state` with nothing to press. A real `agy` 1.5.11 (2026-11-21) showed its hooks over ACP: six events, in a file `hooks.json` of the `config` folder that sits
//! beside its own (`vendors::antigravity_hooks_tests`). So the pill does what it does for every other agent: it puts Cursio's own named hook into that file, and the pane is then the quiet one
//! of an agent that says how it is. The windows are GPUI's test platform and the program in front of the pane is only named: nothing starts, and no real Antigravity is run. The folders are in the
//! throwaway home that the window pins for the test (`probe::lock_window`); the program has no variable of its own that moves them, so nothing in the environment of the run is read.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::{spots, window};
use super::*;
use crate::wire::{AgentState, PaneStatus};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, Entity, TestAppContext};
use std::path::PathBuf;

type Opened = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

fn agy() -> crate::welcome::Agent {
    crate::welcome::Agent::from(crate::vendors::VendorId::Antigravity)
}

/// A window with one tab whose pane holds Antigravity: `process` is the program in front of its terminal, as the rail and the head read it.
fn agy_window(cx: &mut TestAppContext) -> Opened {
    window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.candidates = vec![
            Agent { name: "Antigravity".to_string(), command: "agy".to_string(), listed: true, twin: None },
            Agent { name: "Claude Code".to_string(), command: "claude".to_string(), listed: true, twin: None },
        ];
        tab_of(&mut ws, &[1], "agy", window, cx);
        ws.panes[&1].terminal.update(cx, |term, _| term.process = Some("agy".to_string()));
        ws
    })
}

/// The root that holds its customization, `<home>/.gemini/config`, where its hooks file is.
fn config_folder() -> PathBuf {
    crate::procinfo::home().expect("the window pinned a throwaway home for this test").join(".gemini").join("config")
}

/// How the agent says it is working, as the hooks of a real agent say it.
fn at_work(agent: &str) -> PaneStatus {
    PaneStatus {
        state: AgentState::Working,
        message: Some("Running tests".to_string()),
        serial: 1,
        task: Some("Check the pill".to_string()),
        activity: None,
        agent: Some(agent.to_string()),
        subagents: Vec::new(),
        session: None,
        doing: None,
    }
}

fn look(cx: &mut TestAppContext, opened: &Opened) {
    cx.update(|cx| opened.2.update(cx, |ws, cx| ws.look_at_silent_agents(cx)));
}

fn press_set_up(cx: &mut TestAppContext, opened: &Opened) {
    cx.update(|cx| opened.2.update(cx, |ws, cx| ws.set_up_pane(1, cx)));
}

/// The rail's entry for the pane: what the head of the pane reads is made by the same `silence_of`.
fn entry_of(cx: &mut TestAppContext, opened: &Opened, pane: PaneId) -> crate::rail::Agent {
    cx.update(|cx| opened.2.read(cx).agents(cx).into_iter().find(|agent| agent.key.1 == pane).expect("the pane is an agent's"))
}

fn silence(cx: &mut TestAppContext, opened: &Opened, seen: bool) -> Option<crate::rail::Silence> {
    cx.update(|cx| opened.2.read(cx).silence_of(Some("agy"), false, seen))
}

fn note_of(cx: &mut TestAppContext, opened: &Opened) -> Option<(String, bool)> {
    cx.update(|cx| opened.2.read(cx).panes[&1].note.as_ref().map(|note| (note.text.clone(), note.bad)))
}

fn hooks_file() -> serde_json::Value {
    let text = std::fs::read_to_string(config_folder().join("hooks.json")).expect("the pill wrote hooks.json");
    serde_json::from_str(&text).expect("hooks.json is JSON")
}

#[gpui_kit::test]
fn the_head_of_an_antigravity_pane_offers_to_set_it_up_and_the_pill_puts_the_hook_into_its_config_folder(cx: &mut TestAppContext) {
    let opened = agy_window(cx);
    assert!(!config_folder().exists(), "the throwaway home has no Antigravity in it yet");
    look(cx, &opened);
    // Before: an Antigravity that says nothing and has nothing of Cursio's in its folders is the pill's case, as Claude Code's is.
    assert_eq!(silence(cx, &opened, false), Some(crate::rail::Silence::SetUp(agy())), "the head of the pane offers `Set up Antigravity`");
    let entry = entry_of(cx, &opened, 1);
    assert_eq!((entry.name.as_str(), entry.silence), ("Antigravity", Some(crate::rail::Silence::SetUp(agy()))), "and so does the rail: {entry:?}");
    assert_eq!(agy().title(), "Antigravity", "the pill's words are `Set up` and the card's name");

    press_set_up(cx, &opened);

    // The press is what it is for every agent: a hook in its folder, a note that says what was done, and no word that Antigravity has nothing to install.
    let note = note_of(cx, &opened).expect("the pane says what was done");
    assert_eq!(note, ("Set up. Antigravity says how it is from its next start".to_string(), false), "{note:?}");
    assert!(!note.0.contains("nothing to install"), "{note:?}");
    let hooks = hooks_file();
    let ours = hooks.get("cursio").and_then(|hook| hook.as_object()).expect("the file is keyed by the NAME of a hook, and Cursio's is `cursio`");
    let events: Vec<&str> = ours.keys().map(String::as_str).collect();
    assert_eq!(events, ["SessionStart", "PreInvocation", "PreToolUse", "PostToolUse", "Stop"], "the five events that Cursio sets, in the order of the card");
    // The layouts that the real program accepts: a flat list of handlers for four events, and a list of groups for the two that bracket a tool.
    for event in ["SessionStart", "PreInvocation", "Stop"] {
        let handler = ours[event][0].clone();
        assert_eq!(handler["type"], "command", "{event}: {handler}");
        assert!(handler["command"].as_str().is_some_and(|command| command.contains("hook antigravity")), "{event} calls Cursio for Antigravity: {handler}");
    }
    for event in ["PreToolUse", "PostToolUse"] {
        let group = ours[event][0].clone();
        assert!(group.get("matcher").is_some() && group["hooks"][0]["type"] == "command", "{event}: a group with its matcher: {group}");
        assert!(group["hooks"][0]["command"].as_str().is_some_and(|command| command.contains("hook antigravity")), "{event}: {group}");
    }
    assert!(!events.contains(&"PostInvocation"), "PostInvocation was seen and says nothing that the others do not: {events:?}");
    assert!(!config_folder().join("mcp_config.json").exists(), "nothing else of its folder is touched");
}

#[gpui_kit::test]
fn after_the_pill_the_head_reads_the_state_of_an_antigravity_as_it_does_for_the_others(cx: &mut TestAppContext) {
    let opened = agy_window(cx);
    look(cx, &opened);
    press_set_up(cx, &opened);
    // The folder is done: the pill is gone, and an Antigravity that began before it was and works with no word of its own is the one that wants a restart.
    assert_eq!(silence(cx, &opened, false), None, "no `Set up Antigravity` is left in the head");
    assert_eq!(silence(cx, &opened, true), Some(crate::rail::Silence::Restart(agy())), "an Antigravity that began before the hook says how it is from its next start");
    // The next Antigravity says how it is through its hooks, as Claude Code's does: the same look, no pill and nothing guessed from the screen.
    cx.update(|cx| {
        let ws = opened.2.read(cx);
        let terminal = ws.panes[&1].terminal.clone();
        terminal.update(cx, |term, _| term.status = Some(at_work("antigravity")));
    });
    let antigravity = entry_of(cx, &opened, 1);
    assert_eq!((antigravity.look, antigravity.silence, antigravity.guessed), (crate::rail::Look::Working, None, false), "{antigravity:?}");
    // A second tab with Claude Code, set up and at work, is read the same way: what the head shows is one thing for every agent.
    cx.update_window(opened.1, |_, window, cx| {
        opened.2.update(cx, |ws, cx| {
            tab_of(ws, &[2], "claude", window, cx);
            ws.panes[&2].terminal.update(cx, |term, _| {
                term.process = Some("claude".to_string());
                term.status = Some(at_work("claude"));
            });
        });
    })
    .expect("the window");
    let claude = entry_of(cx, &opened, 2);
    assert_eq!((claude.look, claude.silence, claude.guessed), (antigravity.look, antigravity.silence, antigravity.guessed), "Antigravity reads as Claude Code does: {claude:?}");
}

#[gpui_kit::test]
fn a_second_press_changes_nothing_and_says_the_same(cx: &mut TestAppContext) {
    let opened = agy_window(cx);
    look(cx, &opened);
    press_set_up(cx, &opened);
    let first = std::fs::read_to_string(config_folder().join("hooks.json")).expect("hooks.json");
    press_set_up(cx, &opened);
    assert_eq!(std::fs::read_to_string(config_folder().join("hooks.json")).expect("hooks.json"), first, "the second press writes nothing new");
    assert_eq!(note_of(cx, &opened), Some(("Set up. Antigravity says how it is from its next start".to_string(), false)));
}

#[gpui_kit::test]
fn the_hooks_of_a_person_who_has_some_are_kept_when_the_pill_is_pressed(cx: &mut TestAppContext) {
    let opened = agy_window(cx);
    // What a person wrote by hand, in the place where Antigravity reads it: a hook of his own with a name of his own, which has a `Stop` of its own.
    let mine = r#"{"orb":{"Stop":[{"type":"command","command":"/usr/local/bin/my-stop-hook"}]}}"#;
    std::fs::create_dir_all(config_folder()).expect("a folder in the throwaway home");
    std::fs::write(config_folder().join("hooks.json"), mine).expect("his hooks");
    look(cx, &opened);
    assert_eq!(silence(cx, &opened, false), Some(crate::rail::Silence::SetUp(agy())), "his own hook is not Cursio's: the pill is still offered");
    press_set_up(cx, &opened);
    let hooks = hooks_file();
    assert_eq!(hooks["orb"]["Stop"][0]["command"], "/usr/local/bin/my-stop-hook", "his hook is kept, name and all: {hooks}");
    assert!(hooks["cursio"]["Stop"][0]["command"].as_str().is_some_and(|command| command.contains("hook antigravity")), "and Cursio's is added beside it, under its own name: {hooks}");
    assert_eq!(note_of(cx, &opened).map(|(_, bad)| bad), Some(false), "set up with no trouble");
}

#[gpui_kit::test]
fn the_pill_in_the_head_of_an_antigravity_pane_is_drawn_with_its_name_and_is_gone_once_it_is_set_up(cx: &mut TestAppContext) {
    let opened = agy_window(cx);
    // A window wide enough for the head to say it in full: `Can't see its state` and the pill `Set up Antigravity`.
    cx.update_window(opened.1, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(1100.0), gpui_kit::px(640.0)));
        window.bounds_changed(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    look(cx, &opened);
    let drawn = spots(cx, opened.1, "pane-set-up");
    assert!(drawn.contains_key("pane-set-up-1"), "the pill is drawn, and a script presses it by this name: {drawn:?}");
    press_set_up(cx, &opened);
    let drawn = spots(cx, opened.1, "pane-set-up");
    assert!(drawn.is_empty(), "the head of the pane has no pill once Antigravity is set up: {drawn:?}");
}
