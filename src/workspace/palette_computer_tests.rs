//! The agents that a window on a Computer lists in the palette (the one search, and `New Thread with...`) are the ones that Computer said it has (`Told::found`), and not the ones that this Mac has:
//! an agent that only the Computer has is listed there, and one that only this Mac has is not. Until the Computer has said, and where its Cursio does not tell, the window judges by this Mac's programs as
//! it did, and a window of this Mac never takes what a Computer said. The programs of both are given in the test, never read.

use super::*;
use crate::palette::Choice;
use crate::vendors::VendorId;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::collections::HashSet;

use super::super::door_tests::{quiet_workspace, tab_of};
use super::super::popover_kit::window;

type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// Every program that an agent of the list needs, for a computer that has all of them but the one of `lacks`.
fn programs_but(candidates: &[Agent], lacks: VendorId) -> Vec<String> {
    let merged = catalogue::merged(&crate::config::Config::default());
    let lacked: Vec<String> = merged
        .entries
        .iter()
        .filter(|entry| crate::vendors::by_name(&entry.name) == Some(lacks))
        .map(|entry| entry.needs.clone())
        .chain([lacks.spec().tui_binary.to_string()])
        .collect();
    let all: HashSet<String> = candidates
        .iter()
        .flat_map(|agent| agent.programs())
        .map(str::to_string)
        .chain(merged.entries.iter().map(|entry| entry.needs.clone()))
        .collect();
    all.into_iter().filter(|program| !lacked.contains(program)).collect()
}

/// A window on this Mac with one tab, whose Mac has every program of the list but Gemini's.
fn scene(cx: &mut TestAppContext) -> Scene {
    window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[81], "work", window, cx);
        ws.active = 0;
        ws.found = programs_but(&ws.candidates, VendorId::Gemini).into_iter().collect();
        ws
    })
}

/// The window is on another computer, which has every program of the list but Codex's: Gemini is there and not here, Codex here and not there. It has said so, or (`said` false) it has not.
fn on_a_computer(cx: &mut TestAppContext, workspace: &Entity<Workspace>, said: bool) {
    cx.update(|cx| {
        workspace.update(cx, |ws, cx| {
            ws.machine = Some("devbox".to_string());
            let found = said.then(|| programs_but(&ws.candidates, VendorId::Codex));
            ws.told_programs_there(found);
            cx.notify();
        })
    });
}

/// The agents that the one search of the window lists.
fn listed(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> Vec<Agent> {
    cx.update(|cx| workspace.read(cx).palette_entries(cx))
        .into_iter()
        .filter_map(|entry| match entry.choice {
            Choice::Agent(agent) => Some(agent),
            _ => None,
        })
        .collect()
}

/// Whether the agent of this card is among them.
fn has(rows: &[Agent], vendor: VendorId) -> bool {
    rows.iter().any(|agent| agent.programs().contains(&vendor.spec().tui_binary))
}

/// The rows but those of the agents of these cards, by name.
fn but(rows: &[Agent], these: &[VendorId]) -> Vec<String> {
    rows.iter().filter(|agent| !these.iter().any(|vendor| has(std::slice::from_ref(*agent), *vendor))).map(|agent| agent.name.clone()).collect()
}

#[gpui_kit::test]
fn the_one_search_of_a_window_on_a_computer_lists_the_agents_that_computer_has_and_not_the_ones_this_mac_has(cx: &mut TestAppContext) {
    let (_guard, _handle, workspace) = scene(cx);
    // This Mac has Codex and has not Gemini.
    let here = listed(cx, &workspace);
    assert!(has(&here, VendorId::Codex) && !has(&here, VendorId::Gemini), "{:?}", but(&here, &[]));
    // A Computer that has not said which programs it has is judged by this Mac's, as it was (Cursor Agent is the one row that a window of this Mac takes out for the Grok that its own files show).
    on_a_computer(cx, &workspace, false);
    let unsaid = listed(cx, &workspace);
    assert!(has(&unsaid, VendorId::Codex) && !has(&unsaid, VendorId::Gemini), "{:?}", but(&unsaid, &[]));
    assert_eq!(but(&unsaid, &[VendorId::Cursor]), but(&here, &[VendorId::Cursor]));
    // One that said: it has Gemini and has not Codex, and every other agent stands as it did.
    on_a_computer(cx, &workspace, true);
    let there = listed(cx, &workspace);
    assert!(has(&there, VendorId::Gemini) && !has(&there, VendorId::Codex), "{:?}", but(&there, &[]));
    assert_eq!(but(&there, &[VendorId::Codex, VendorId::Gemini]), but(&unsaid, &[VendorId::Codex, VendorId::Gemini]));
    // A window of this Mac does not take what a Computer said.
    cx.update(|cx| workspace.update(cx, |ws, _| ws.machine = None));
    assert_eq!(listed(cx, &workspace), here);
}

#[gpui_kit::test]
fn a_thread_in_a_window_on_a_computer_is_judged_by_what_that_computer_has(cx: &mut TestAppContext) {
    let (_guard, _handle, workspace) = scene(cx);
    let merged = catalogue::merged(&crate::config::Config::default());
    let entry_of = |vendor: VendorId| merged.entries.iter().find(|entry| crate::vendors::by_name(&entry.name) == Some(vendor)).cloned().expect("the agent is in the list");
    let (codex, gemini) = (entry_of(VendorId::Codex), entry_of(VendorId::Gemini));
    // This Mac has no program on any folder here (`NoProgramsOnPath`: the window reads where programs are, and a test says it is nowhere), so only what the window was told it has stands.
    let _no_path = super::profile_tab::NoProgramsOnPath::new();
    let can_start = |cx: &mut TestAppContext, entry: &catalogue::Entry| cx.update(|cx| workspace.read(cx).standing_in_window(entry).can_start());
    // On this Mac, which has no Gemini, there is none to start.
    assert!(!can_start(cx, &gemini));
    // On the Computer that has Gemini and has not Codex, the one is there to start and the other is not, whatever this Mac has.
    on_a_computer(cx, &workspace, true);
    assert!(can_start(cx, &gemini));
    assert!(!can_start(cx, &codex));
}
