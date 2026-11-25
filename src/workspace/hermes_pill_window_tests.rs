//! A Hermes Agent pane's head must be like the others': its card has hooks now (`vendors::hermes_hooks_tests`: the events that the real Hermes 0.23.2 was SEEN to fire), so the head of a pane that holds
//! Hermes says `Can't see its state` with a `Set up Hermes Agent` pill, and the pill does what it does for every other agent: it puts Cursio's `hooks:` block into the `config.yaml` that Hermes made for
//! itself and Cursio's pairs into its allowlist, and the pane is then the quiet one of an agent that says how it is. A config that has a `hooks:` of its own is refused in words and left as it was. The windows
//! are GPUI's test platform and the program in front of the pane is only named: nothing starts, and no real Hermes is run. The folder is the throwaway home that the window pins for the test
//! (`probe::lock_window`); a `HERMES_HOME` in the environment of the test would move Hermes's folder to the person's own, so the tests do nothing then rather than write there.
//! What the pill writes is read only where Cursio writes it: on Windows `hermes_hooks::command_at` says that Hermes was never run there and writes nothing, so the six tests that read
//! what was written are not built on Windows. There the head offers no pill at all (`hermes_hooks::offered_on`), and the two tests that are built there prove it (a folder that was made, and one that was not),
//! the first of them also what a press that comes by another way comes to.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::window;
#[cfg(not(windows))]
use super::popover_kit::spots;
use super::*;
#[cfg(not(windows))]
use crate::wire::{AgentState, PaneStatus};
#[cfg(not(windows))]
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, Entity, TestAppContext};
use std::path::PathBuf;

type Opened = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// What a person's own config says before Cursio is there: keys that are Hermes's and the person's, none of them `hooks`.
const OWN: &str = "model:\n  default: glm-5.3-flash\n  provider: custom\n\ndisplay:\n  theme: default\n";

/// Hermes Agent is made from its card, as Droid is. (Only the tests that are not built on Windows name it: there no pill is offered.)
#[cfg(not(windows))]
fn hermes_agent() -> crate::welcome::Agent {
    crate::welcome::Agent::from(crate::vendors::VendorId::Hermes)
}

/// Whether the environment of this test run names a home for Hermes, which these tests must not use (they would write into a folder that is not the throwaway one).
fn hermes_home_is_named() -> bool {
    std::env::var_os("HERMES_HOME").is_some()
}

/// A window with one tab whose pane holds Hermes: `process` is the program in front of its terminal, as the rail and the head read it.
fn hermes_window(cx: &mut TestAppContext) -> Opened {
    window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.candidates = vec![
            Agent { name: "Hermes Agent".to_string(), command: "hermes".to_string(), listed: true, twin: None },
            Agent { name: "Claude Code".to_string(), command: "claude".to_string(), listed: true, twin: None },
        ];
        tab_of(&mut ws, &[1], "hermes", window, cx);
        ws.panes[&1].terminal.update(cx, |term, _| term.process = Some("hermes".to_string()));
        ws
    })
}

/// What the throwaway home holds for Hermes: its folder, which is `<home>/.hermes`.
fn hermes_folder() -> PathBuf {
    crate::procinfo::home().expect("the window pinned a throwaway home for this test").join(".hermes")
}

/// The config that Hermes makes the first time it runs, with this text in it.
fn make_config(text: &str) {
    std::fs::create_dir_all(hermes_folder()).expect("a folder in the throwaway home");
    std::fs::write(hermes_folder().join("config.yaml"), text).expect("its config");
}

fn config() -> String {
    std::fs::read_to_string(hermes_folder().join("config.yaml")).expect("the config")
}

/// How the agent says it is working, as the hooks of a real agent say it.
#[cfg(not(windows))]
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
#[cfg(not(windows))]
fn entry_of(cx: &mut TestAppContext, opened: &Opened, pane: PaneId) -> crate::rail::Agent {
    cx.update(|cx| opened.2.read(cx).agents(cx).into_iter().find(|agent| agent.key.1 == pane).expect("the pane is an agent's"))
}

fn silence(cx: &mut TestAppContext, opened: &Opened, seen: bool) -> Option<crate::rail::Silence> {
    cx.update(|cx| opened.2.read(cx).silence_of(Some("hermes"), false, seen))
}

fn note_of(cx: &mut TestAppContext, opened: &Opened) -> Option<(String, bool)> {
    cx.update(|cx| opened.2.read(cx).panes[&1].note.as_ref().map(|note| (note.text.clone(), note.bad)))
}

/// On Windows the head offers no pill for Hermes: Cursio writes nothing of its hooks there (Hermes was never run there to see how it reads them, `hermes_hooks::offered_on`). This test pinned the
/// pill, which a press then turned down; it is mended to the new fact (the offer now agrees with the refusal). A press that comes by another way (`set_up_pane`) still ends in the word of
/// `command_at` in a red note, and nothing is written: the config is as it was, and no consent is made for hooks that were not put in.
#[cfg(windows)]
#[gpui_kit::test]
fn on_windows_the_head_offers_no_pill_and_a_press_that_comes_by_another_way_is_a_red_note_that_says_why(cx: &mut TestAppContext) {
    if hermes_home_is_named() {
        return;
    }
    let opened = hermes_window(cx);
    make_config(OWN);
    look(cx, &opened);
    assert_eq!(silence(cx, &opened, false), None, "no pill: Cursio sets nothing of Hermes's hooks up on Windows, whatever its folder says");
    press_set_up(cx, &opened);
    let (said, bad) = note_of(cx, &opened).expect("the pane says what happened");
    assert!(bad && said.contains("never run on Windows"), "the note is red and says why: {said}");
    assert_eq!(config(), OWN, "the config is as it was");
    assert!(!hermes_folder().join("shell-hooks-allowlist.json").exists(), "nothing is allowed for hooks that were not put in");
}

/// A Hermes that is here and has made no folder yet (its program is in front of the pane) is no case for a pill on Windows either: it was offered one, and the press turned it down.
#[cfg(windows)]
#[gpui_kit::test]
fn on_windows_a_hermes_that_has_made_no_folder_is_offered_no_pill_either(cx: &mut TestAppContext) {
    if hermes_home_is_named() {
        return;
    }
    let opened = hermes_window(cx);
    assert!(!hermes_folder().exists(), "the throwaway home has no Hermes in it yet");
    look(cx, &opened);
    assert_eq!(silence(cx, &opened, false), None, "no pill, for a folder that is not there as for one that is");
}

#[cfg(not(windows))]
#[gpui_kit::test]
fn the_head_of_a_hermes_pane_offers_to_set_it_up_and_the_pill_puts_the_block_and_the_pairs_into_its_folder(cx: &mut TestAppContext) {
    if hermes_home_is_named() {
        return;
    }
    let opened = hermes_window(cx);
    make_config(OWN);
    look(cx, &opened);
    // Before: a Hermes that says nothing and has nothing of Cursio's in its config is the pill's case, as Claude Code's is.
    assert_eq!(silence(cx, &opened, false), Some(crate::rail::Silence::SetUp(hermes_agent())), "the head of the pane offers `Set up Hermes Agent`");
    let entry = entry_of(cx, &opened, 1);
    assert_eq!((entry.name.as_str(), entry.silence), ("Hermes Agent", Some(crate::rail::Silence::SetUp(hermes_agent()))), "and so does the rail: {entry:?}");

    press_set_up(cx, &opened);

    // The press is what it is for every agent: a note that says what was done, and no word that Hermes has nothing to install.
    let note = note_of(cx, &opened).expect("the pane says what was done");
    assert_eq!(note, ("Set up. Hermes Agent says how it is from its next start".to_string(), false), "{note:?}");
    assert!(!note.0.contains("nothing to install"), "the pill's note: {note:?}");
    // The block is in the config after every line of the person's own, the events are the four that Cursio sets up, and each calls Cursio for Hermes.
    let text = config();
    assert!(text.starts_with(OWN), "every line of its own stays where it was:\n{text}");
    for event in crate::vendors::hermes_hooks::HERMES_EVENTS {
        assert!(text.contains(&format!("  {event}:")), "{event} is hooked:\n{text}");
    }
    assert!(text.contains("hook hermes"), "the hooks call Cursio for Hermes:\n{text}");
    // And Hermes is told that they are allowed, a pair for each event, so that it runs them without asking at its next start.
    let allowed: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(hermes_folder().join("shell-hooks-allowlist.json")).expect("the allowlist")).expect("JSON");
    let pairs = allowed["approvals"].as_array().expect("the pairs");
    assert_eq!(pairs.len(), crate::vendors::hermes_hooks::HERMES_EVENTS.len(), "{allowed}");
    for event in crate::vendors::hermes_hooks::HERMES_EVENTS {
        assert!(pairs.iter().any(|pair| pair["event"] == event && pair["command"].as_str().is_some_and(|command| command.contains("hook hermes"))), "{event} is allowed: {allowed}");
    }
}

#[cfg(not(windows))]
#[gpui_kit::test]
fn after_the_pill_the_head_reads_the_state_of_a_hermes_as_it_does_for_the_others(cx: &mut TestAppContext) {
    if hermes_home_is_named() {
        return;
    }
    let opened = hermes_window(cx);
    make_config(OWN);
    look(cx, &opened);
    press_set_up(cx, &opened);
    // The folder is done: the pill is gone, and a Hermes that began before it was and works with no word of its own is the one that wants a restart.
    assert_eq!(silence(cx, &opened, false), None, "no `Set up Hermes Agent` is left in the head");
    assert_eq!(silence(cx, &opened, true), Some(crate::rail::Silence::Restart(hermes_agent())), "a Hermes that began before the hooks says how it is from its next start");
    // The next Hermes says how it is through its hooks, as Claude Code's does: the same look, no pill and nothing guessed from the screen.
    cx.update(|cx| {
        let ws = opened.2.read(cx);
        let hermes = ws.panes[&1].terminal.clone();
        hermes.update(cx, |term, _| term.status = Some(at_work("hermes")));
    });
    let hermes = entry_of(cx, &opened, 1);
    assert_eq!((hermes.look, hermes.silence, hermes.guessed), (crate::rail::Look::Working, None, false), "{hermes:?}");
}

#[cfg(not(windows))]
#[gpui_kit::test]
fn a_second_press_changes_nothing_and_says_the_same(cx: &mut TestAppContext) {
    if hermes_home_is_named() {
        return;
    }
    let opened = hermes_window(cx);
    make_config(OWN);
    look(cx, &opened);
    press_set_up(cx, &opened);
    let (first, allowlist) = (config(), std::fs::read_to_string(hermes_folder().join("shell-hooks-allowlist.json")).expect("the allowlist"));
    press_set_up(cx, &opened);
    assert_eq!(config(), first, "the second press writes nothing new in the config");
    assert_eq!(std::fs::read_to_string(hermes_folder().join("shell-hooks-allowlist.json")).expect("the allowlist"), allowlist, "nor in the allowlist");
    assert_eq!(note_of(cx, &opened), Some(("Set up. Hermes Agent says how it is from its next start".to_string(), false)));
}

#[cfg(not(windows))]
#[gpui_kit::test]
fn a_config_with_a_hooks_key_of_its_own_is_refused_in_words_and_left_as_it_was(cx: &mut TestAppContext) {
    if hermes_home_is_named() {
        return;
    }
    let opened = hermes_window(cx);
    // What a person wrote by hand: his own `hooks:`. Cursio puts no second key of that name beside it, and never edits his lines.
    let mine = format!("{OWN}\nhooks:\n  pre_llm_call:\n    - command: /usr/local/bin/my-hook\n");
    make_config(&mine);
    look(cx, &opened);
    assert_eq!(silence(cx, &opened, false), Some(crate::rail::Silence::SetUp(hermes_agent())), "his own hook is not Cursio's: the pill is still offered");
    press_set_up(cx, &opened);
    let (said, bad) = note_of(cx, &opened).expect("the pane says what happened");
    assert!(bad && said.contains("`hooks:` of its own"), "the note is red and says why: {said}");
    assert_eq!(config(), mine, "his config is as it was");
    assert!(!hermes_folder().join("shell-hooks-allowlist.json").exists(), "nothing is allowed for hooks that were not put in");
}

#[cfg(not(windows))]
#[gpui_kit::test]
fn a_hermes_that_never_ran_has_no_config_and_none_is_made_for_it(cx: &mut TestAppContext) {
    if hermes_home_is_named() {
        return;
    }
    let opened = hermes_window(cx);
    assert!(!hermes_folder().exists(), "the throwaway home has no Hermes in it yet");
    look(cx, &opened);
    press_set_up(cx, &opened);
    let (said, bad) = note_of(cx, &opened).expect("the pane says what happened");
    assert!(bad && said.contains("is not there yet"), "the note is red and says that Hermes makes its config when it first runs: {said}");
    assert!(!hermes_folder().join("config.yaml").exists() && !hermes_folder().join("shell-hooks-allowlist.json").exists(), "nothing was made in the folder of a Hermes that never ran");
}

#[cfg(not(windows))]
#[gpui_kit::test]
fn the_pill_in_the_head_of_a_hermes_pane_is_drawn_with_its_name_and_is_gone_once_hermes_is_set_up(cx: &mut TestAppContext) {
    if hermes_home_is_named() {
        return;
    }
    let opened = hermes_window(cx);
    make_config(OWN);
    // A window wide enough for the head to say it in full: `Can't see its state` and the pill `Set up Hermes Agent`.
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
    assert!(drawn.is_empty(), "the head of the pane has no pill once Hermes is set up: {drawn:?}");
}
