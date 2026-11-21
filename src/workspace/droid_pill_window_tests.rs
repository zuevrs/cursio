//! b3164 (his A1040c, 2026-11-21, «у него tui должен быть как и у всех остальных»): the head of a pane that holds Droid said `Can't see its state` with a `Set up Droid` pill, and the pill answered
//! `droid has nothing to install`, because Droid's card had no hooks to put into its folder. The card has them now (`vendors::droid_hooks_tests`: the events that the real Droid 1.17.0 was SEEN to
//! fire), so the pill does what it does for every other agent: it puts them into the folder of the person's Droid, and the pane is then the quiet one of an agent that says how it is. The windows
//! are GPUI's test platform and the program in front of the pane is only named: nothing starts, and no real Droid is run. The folder is the throwaway home that the window pins for the test
//! (`probe::lock_window`); a `FACTORY_HOME_OVERRIDE` in the environment of the test would move Droid's folder to the person's own, so the tests do nothing then rather than write there.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::{spots, window};
use super::*;
use crate::wire::{AgentState, PaneStatus};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, Entity, TestAppContext};
use std::path::PathBuf;

type Opened = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// Droid has no name of its own in `welcome::Agent` (which names the nine that were variants): the agent is made from its card.
fn droid_agent() -> crate::welcome::Agent {
    crate::welcome::Agent::from(crate::vendors::VendorId::Droid)
}

/// Whether the environment of this test run names a home for Droid, which this test must not use (it would write into a folder that is not the throwaway one).
fn droid_home_is_named() -> bool {
    std::env::var_os("FACTORY_HOME_OVERRIDE").is_some()
}

/// A window with one tab whose pane holds Droid: `process` is the program in front of its terminal, as the rail and the head read it.
fn droid_window(cx: &mut TestAppContext) -> Opened {
    window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.candidates = vec![
            Agent { name: "Droid".to_string(), command: "droid".to_string(), listed: true, twin: None },
            Agent { name: "Claude Code".to_string(), command: "claude".to_string(), listed: true, twin: None },
        ];
        tab_of(&mut ws, &[1], "droid", window, cx);
        ws.panes[&1].terminal.update(cx, |term, _| term.process = Some("droid".to_string()));
        ws
    })
}

/// What the throwaway home holds for Droid: its folder, which is `<home>/.factory`.
fn droid_folder() -> PathBuf {
    crate::procinfo::home().expect("the window pinned a throwaway home for this test").join(".factory")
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
    cx.update(|cx| opened.2.read(cx).silence_of(Some("droid"), false, seen))
}

fn note_of(cx: &mut TestAppContext, opened: &Opened) -> Option<(String, bool)> {
    cx.update(|cx| opened.2.read(cx).panes[&1].note.as_ref().map(|note| (note.text.clone(), note.bad)))
}

fn hooks_file() -> serde_json::Value {
    let text = std::fs::read_to_string(droid_folder().join("hooks.json")).expect("the pill wrote hooks.json");
    serde_json::from_str(&text).expect("hooks.json is JSON")
}

#[gpui_kit::test]
fn the_head_of_a_droid_pane_offers_to_set_it_up_and_the_pill_puts_the_hooks_into_droids_folder(cx: &mut TestAppContext) {
    if droid_home_is_named() {
        return;
    }
    let opened = droid_window(cx);
    assert!(!droid_folder().exists(), "the throwaway home has no Droid in it yet");
    look(cx, &opened);
    // Before: a Droid that says nothing and has nothing of Cursio's in its folder is the pill's case, as Claude Code's is.
    assert_eq!(silence(cx, &opened, false), Some(crate::rail::Silence::SetUp(droid_agent())), "the head of the pane offers `Set up Droid`");
    let entry = entry_of(cx, &opened, 1);
    assert_eq!((entry.name.as_str(), entry.silence), ("Droid", Some(crate::rail::Silence::SetUp(droid_agent()))), "and so does the rail: {entry:?}");
    assert_eq!(droid_agent().title(), "Droid", "the pill's words are `Set up` and the card's name");

    press_set_up(cx, &opened);

    // The press is what it is for every agent: hooks in its folder, a note that says what was done, and no word that Droid has nothing to install.
    let note = note_of(cx, &opened).expect("the pane says what was done");
    assert_eq!(note, ("Set up. Droid says how it is from its next start".to_string(), false), "{note:?}");
    assert!(!note.0.contains("nothing to install"), "b3164: {note:?}");
    let hooks = hooks_file();
    let events: Vec<&str> = hooks.as_object().expect("hooks.json is keyed by event name").keys().map(String::as_str).collect();
    for event in ["SessionStart", "UserPromptSubmit", "Notification", "Stop", "SessionEnd"] {
        assert!(events.contains(&event), "{event} is hooked: {events:?}");
        let hooked = hooks[event][0]["hooks"][0].clone();
        assert_eq!(hooked["type"], "command", "{event}: {hooked}");
        assert!(hooked["command"].as_str().is_some_and(|command| command.contains("hook droid")), "{event} calls Cursio for Droid: {hooked}");
    }
    assert!(!events.contains(&"PermissionRequest"), "PermissionRequest is not an event of Droid, and is never written: {events:?}");
    assert!(!droid_folder().join("settings.json").exists(), "a person with no `hooks` in `settings.json` gets `hooks.json` alone, and nothing is made of settings.json");
}

#[gpui_kit::test]
fn after_the_pill_the_head_reads_the_state_of_a_droid_as_it_does_for_the_others(cx: &mut TestAppContext) {
    if droid_home_is_named() {
        return;
    }
    let opened = droid_window(cx);
    look(cx, &opened);
    press_set_up(cx, &opened);
    // The folder is done: the pill is gone, and a Droid that began before it was and works with no word of its own is the one that wants a restart.
    assert_eq!(silence(cx, &opened, false), None, "no `Set up Droid` is left in the head");
    assert_eq!(silence(cx, &opened, true), Some(crate::rail::Silence::Restart(droid_agent())), "a Droid that began before the hooks says how it is from its next start");
    // The next Droid says how it is through its hooks, as Claude Code's does: the same look, no pill and nothing guessed from the screen.
    cx.update(|cx| {
        let ws = opened.2.read(cx);
        let droid = ws.panes[&1].terminal.clone();
        droid.update(cx, |term, _| term.status = Some(at_work("droid")));
    });
    let droid = entry_of(cx, &opened, 1);
    assert_eq!((droid.look, droid.silence, droid.guessed), (crate::rail::Look::Working, None, false), "{droid:?}");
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
    assert_eq!((claude.look, claude.silence, claude.guessed), (droid.look, droid.silence, droid.guessed), "Droid reads as Claude Code does: {claude:?}");
}

#[gpui_kit::test]
fn a_second_press_changes_nothing_and_says_the_same(cx: &mut TestAppContext) {
    if droid_home_is_named() {
        return;
    }
    let opened = droid_window(cx);
    look(cx, &opened);
    press_set_up(cx, &opened);
    let first = std::fs::read_to_string(droid_folder().join("hooks.json")).expect("hooks.json");
    press_set_up(cx, &opened);
    assert_eq!(std::fs::read_to_string(droid_folder().join("hooks.json")).expect("hooks.json"), first, "the second press writes nothing new");
    assert_eq!(note_of(cx, &opened), Some(("Set up. Droid says how it is from its next start".to_string(), false)));
}

#[gpui_kit::test]
fn the_hooks_of_a_person_who_has_some_are_kept_when_the_pill_is_pressed(cx: &mut TestAppContext) {
    if droid_home_is_named() {
        return;
    }
    let opened = droid_window(cx);
    // What a person wrote by hand: his own `Stop` hook, in the folder where Droid reads it.
    let mine = r#"{"Stop":[{"hooks":[{"type":"command","command":"/usr/local/bin/my-stop-hook"}]}]}"#;
    std::fs::create_dir_all(droid_folder()).expect("a folder in the throwaway home");
    std::fs::write(droid_folder().join("hooks.json"), mine).expect("his hooks");
    look(cx, &opened);
    assert_eq!(silence(cx, &opened, false), Some(crate::rail::Silence::SetUp(droid_agent())), "his own hook is not Cursio's: the pill is still offered");
    press_set_up(cx, &opened);
    let hooks = hooks_file();
    let stop: Vec<String> = hooks["Stop"].as_array().expect("Stop entries").iter().filter_map(|entry| entry["hooks"][0]["command"].as_str()).map(str::to_string).collect();
    assert!(stop.iter().any(|command| command == "/usr/local/bin/my-stop-hook"), "his hook is kept: {stop:?}");
    assert!(stop.iter().any(|command| command.contains("hook droid")), "and Cursio's is added beside it: {stop:?}");
    assert_eq!(note_of(cx, &opened).map(|(_, bad)| bad), Some(false), "set up with no trouble");
}

#[gpui_kit::test]
fn the_pill_in_the_head_of_a_droid_pane_is_drawn_with_its_name_and_is_gone_once_droid_is_set_up(cx: &mut TestAppContext) {
    if droid_home_is_named() {
        return;
    }
    let opened = droid_window(cx);
    // A window wide enough for the head to say it in full: `Can't see its state` and the pill `Set up Droid`.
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
    assert!(drawn.is_empty(), "the head of the pane has no pill once Droid is set up: {drawn:?}");
}
