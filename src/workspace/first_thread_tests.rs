//! The first tab of a window that has no tab to restore (`build87_thread_first_next`, t1). Where a new tab is a Thread (`new_tab`, which is what a
//! person's window says unless the config says `terminal`), the first tab is an EMPTY Thread with the agent that is ready, as the plus and the New Tab
//! key make one; it is a plain shell only where `new_tab = "terminal"` says so, and on another computer. A window that restores its tabs is not touched.
//! An untouched Thread is the pristine first tab that the first run's Start takes away when a folder is opened: a Thread with a word in its field or
//! with something said in it stays, and the folder opens beside it. The windows are GPUI's test platform whose session is closed: nothing is spawned,
//! and the agents of the catalogue are the config's own (`sh` is on every machine; a name that is nowhere is not).

use super::door_tests::quiet_workspace;
use super::popover_kit::window;
use super::*;
use crate::chat::Event as Said;
use crate::config::{AcpAgentConfig, NewTabOpens};
use gpui_kit::{AnyWindowHandle, TestAppContext};

pub(super) type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// A window as Cursio opens it with nothing saved to restore (`Workspace::restore` with the state of a new home), whose config says what a new tab
/// opens (`new_tab`) and which agents there are: `(name, program)` each. The Thread's folder is the home folder, as it is when Cursio is launched
/// from the Dock and its first tab stands under the first run's card.
pub(super) fn opened(cx: &mut TestAppContext, new_tab: Option<NewTabOpens>, agents: &[(&'static str, &'static str)]) -> Scene {
    let agents: Vec<AcpAgentConfig> = agents.iter().map(|(name, program)| AcpAgentConfig { name: name.to_string(), command: program.to_string(), ..Default::default() }).collect();
    let scene = window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.config.builtin_agents = Some(false);
        ws.config.new_tab = new_tab;
        ws.config.own_acp = agents;
        ws.config.default_chat_agent = Some("Alpha".to_string());
        // What the Mac the test runs on remembers of its own projects (`state.json`) is not what the test is about.
        ws.projects.recents = projects::Recents::new(&[]);
        ws.projects.agents = Default::default();
        ws.restore(&State::default(), window, cx);
        ws
    });
    let home = crate::procinfo::home().expect("a home folder");
    let terminal = first_terminal(&scene.2, cx);
    cx.update(|cx| terminal.update(cx, |terminal, _| terminal.cwd = Some(home)));
    scene
}

/// The terminal of the pane that the first tab holds.
pub(super) fn first_terminal(workspace: &Entity<Workspace>, cx: &mut TestAppContext) -> Entity<Terminal> {
    cx.update(|cx| {
        let ws = workspace.read(cx);
        ws.panes[&ws.tabs[0].focused].terminal.clone()
    })
}

/// What the first pane is: the agent of its Thread (None for a shell), whether that Thread has no agent, how many rows it holds, and the line
/// that was typed into its shell.
fn first_pane(workspace: &Entity<Workspace>, cx: &mut TestAppContext) -> (Option<String>, bool, usize, Option<String>) {
    cx.update(|cx| {
        let ws = workspace.read(cx);
        let terminal = ws.panes[&ws.tabs[0].focused].terminal.read(cx);
        let log = terminal.chat();
        (log.map(|log| log.who.clone()), log.is_some_and(|log| log.agentless), log.map_or(0, |log| log.items.len()), terminal.initial_command().map(str::to_string))
    })
}

#[gpui_kit::test]
fn a_window_with_no_saved_tab_opens_an_empty_thread_with_the_agent_that_is_ready(cx: &mut TestAppContext) {
    let (_guard, _handle, workspace) = opened(cx, Some(NewTabOpens::Thread), &[("Alpha", crate::testkit::PROGRAM_HERE), ("Beta", crate::testkit::PROGRAM_HERE)]);
    assert_eq!(cx.update(|cx| workspace.read(cx).tabs.len()), 1, "one tab");
    let (who, agentless, rows, line) = first_pane(&workspace, cx);
    assert_eq!(who.as_deref(), Some("Alpha"), "the first tab is a Thread, with the default agent, which is ready");
    assert!(!agentless, "it has an agent");
    assert_eq!(rows, 0, "and nothing said in it: it is empty");
    let line = line.expect("the Thread starts its agent as the plus does");
    assert!(line.contains("acp --name \"Alpha\""), "its agent is started through the chat: {line}");
}

#[gpui_kit::test]
fn the_agent_of_the_first_thread_is_the_first_that_is_ready_when_the_default_is_not(cx: &mut TestAppContext) {
    // The config names Alpha, which is nowhere; Beta is the first that can be started, and a Thread never starts what is not there.
    let (_guard, _handle, workspace) = opened(cx, Some(NewTabOpens::Thread), &[("Alpha", "no-such-agent-anywhere-87"), ("Beta", crate::testkit::PROGRAM_HERE)]);
    let (who, agentless, _, line) = first_pane(&workspace, cx);
    assert_eq!(who.as_deref(), Some("Beta"), "the first agent that is ready");
    assert!(!agentless);
    assert!(line.is_some_and(|line| line.contains("acp --name \"Beta\"")));
}

#[gpui_kit::test]
fn with_no_agent_ready_the_first_thread_has_none_and_nothing_is_run_for_the_person(cx: &mut TestAppContext) {
    let (_guard, _handle, workspace) = opened(cx, Some(NewTabOpens::Thread), &[("Alpha", "no-such-agent-anywhere-87")]);
    let (who, agentless, rows, line) = first_pane(&workspace, cx);
    assert!(who.is_some(), "the first tab is a Thread all the same");
    assert!(agentless, "a Thread with no agent in it, which says that none was found");
    assert_eq!(rows, 0);
    assert_eq!(line, None, "no command is typed into its shell");
}

#[gpui_kit::test]
fn the_setting_that_returns_the_new_tab_to_the_terminal_returns_the_first_tab_too(cx: &mut TestAppContext) {
    let (_guard, _handle, workspace) = opened(cx, Some(NewTabOpens::Terminal), &[("Alpha", crate::testkit::PROGRAM_HERE)]);
    assert_eq!(cx.update(|cx| workspace.read(cx).tabs.len()), 1);
    let (who, _, _, line) = first_pane(&workspace, cx);
    assert_eq!(who, None, "a plain shell, with the setting at terminal");
    assert_eq!(line, None, "and nothing typed into it");
}

#[gpui_kit::test]
fn the_window_of_another_computer_keeps_a_shell_for_its_first_tab(cx: &mut TestAppContext) {
    // What a Thread there is made of (which agents that computer has) is not known from here: its first tab is the shell it always was.
    let scene = window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.machine = Some("elsewhere".to_string());
        ws.config.builtin_agents = Some(false);
        ws.config.new_tab = Some(NewTabOpens::Thread);
        ws.config.own_acp = vec![AcpAgentConfig { name: "Alpha".to_string(), command: crate::testkit::PROGRAM_HERE.to_string(), ..Default::default() }];
        ws.restore(&State::default(), window, cx);
        ws
    });
    let (who, _, _, line) = first_pane(&scene.2, cx);
    assert_eq!(who, None, "a shell on a Computer");
    assert_eq!(line, None);
}

#[gpui_kit::test]
fn a_window_that_restores_saved_tabs_gets_no_thread_of_its_own(cx: &mut TestAppContext) {
    let text = serde_json::json!({
        "server_id": 4_000_000_011_u64,
        "active": 0,
        "tabs": [{ "root": { "leaf": { "pane": 1, "cwd": null } }, "focused": 1, "name": "kept" }]
    })
    .to_string();
    let state: State = serde_json::from_str(&text).expect("a layout this build reads");
    let (_guard, _handle, workspace) = window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.config.builtin_agents = Some(false);
        ws.config.new_tab = Some(NewTabOpens::Thread);
        ws.config.own_acp = vec![AcpAgentConfig { name: "Alpha".to_string(), command: crate::testkit::PROGRAM_HERE.to_string(), ..Default::default() }];
        ws.persist = true;
        ws.restore(&state, window, cx);
        ws.save_task = None;
        ws.persist = false;
        ws
    });
    cx.update(|cx| {
        let ws = workspace.read(cx);
        assert_eq!(ws.tabs.len(), 1, "the saved tab and no other");
        assert_eq!(ws.tabs[0].name.as_deref(), Some("kept"));
        assert!(ws.panes[&ws.tabs[0].focused].terminal.read(cx).chat().is_none(), "a shell, as it was saved: nothing was made into a Thread");
    });
}

// ---- what takes the untouched first tab away ----------------------------------------------------------------------------------------------

/// A folder of its own in the temp folder with no git in it, called `Notes`. The folder that holds it is the one to remove (`gone`).
fn a_folder(name: &str) -> PathBuf {
    let base = crate::os_fs::canonical(std::env::temp_dir()).unwrap_or_else(|_| std::env::temp_dir());
    let notes = base.join(format!("cursio-first-thread-{}-{name}", std::process::id())).join("Notes");
    std::fs::create_dir_all(&notes).expect("a folder");
    notes
}

fn gone(notes: &Path) {
    let _ = std::fs::remove_dir_all(notes.parent().expect("a folder that holds it"));
}

fn start(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, folder: &Path) {
    handle
        .update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.start_in_folder(folder.to_path_buf(), window, cx)))
        .expect("the window is open");
}

/// The folder of each tab and whether it is a Thread, in the order of the tabs.
fn tabs(workspace: &Entity<Workspace>, cx: &mut TestAppContext) -> Vec<(Option<PathBuf>, bool)> {
    cx.update(|cx| {
        let ws = workspace.read(cx);
        ws.tabs
            .iter()
            .map(|tab| {
                let terminal = ws.panes[&tab.focused].terminal.read(cx);
                (terminal.cwd.clone(), terminal.chat().is_some())
            })
            .collect()
    })
}

#[gpui_kit::test]
fn a_folder_opened_over_an_untouched_thread_replaces_it_with_a_thread_in_that_folder(cx: &mut TestAppContext) {
    let notes = a_folder("replaces");
    let (_guard, handle, workspace) = opened(cx, Some(NewTabOpens::Thread), &[("Alpha", crate::testkit::PROGRAM_HERE)]);
    let first = cx.update(|cx| workspace.read(cx).tabs[0].id);
    start(cx, handle, &workspace, &notes);
    let seen = tabs(&workspace, cx);
    assert_eq!(seen.len(), 1, "the Thread that nobody used is gone and the folder is the only tab: {seen:?}");
    assert_eq!(seen[0], (Some(notes.clone()), true), "the folder's tab is a Thread, as the one it replaced was");
    assert_ne!(cx.update(|cx| workspace.read(cx).tabs[0].id), first, "it is a tab of its own");
    gone(&notes);
}

#[gpui_kit::test]
fn a_folder_opened_over_a_thread_with_a_word_typed_in_its_field_opens_beside_it(cx: &mut TestAppContext) {
    let notes = a_folder("typed");
    let (_guard, handle, workspace) = opened(cx, Some(NewTabOpens::Thread), &[("Alpha", crate::testkit::PROGRAM_HERE)]);
    let chat = cx.update(|cx| {
        let ws = workspace.read(cx);
        ws.panes[&ws.tabs[0].focused].chat.clone().expect("the Thread has its view")
    });
    cx.update_window(handle, |_, window, cx| chat.update(cx, |chat, cx| chat.type_text("fix the parser", window, cx))).unwrap();
    start(cx, handle, &workspace, &notes);
    let seen = tabs(&workspace, cx);
    assert_eq!(seen.len(), 2, "the Thread with words in its field stays: {seen:?}");
    assert_eq!(seen[1].0, Some(notes.clone()), "and the folder is a new tab");
    gone(&notes);
}

#[gpui_kit::test]
fn a_folder_opened_over_a_thread_that_has_said_something_opens_beside_it(cx: &mut TestAppContext) {
    let notes = a_folder("said");
    let (_guard, handle, workspace) = opened(cx, Some(NewTabOpens::Thread), &[("Alpha", crate::testkit::PROGRAM_HERE)]);
    let terminal = first_terminal(&workspace, cx);
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| {
            terminal.hears(&[Said::Reset, Said::Hello { who: "Alpha".to_string(), cwd: String::new(), ready: true, session: None }, Said::User { text: "hello".to_string(), queued: false, files: Vec::new() }], cx)
        });
    });
    start(cx, handle, &workspace, &notes);
    let seen = tabs(&workspace, cx);
    assert_eq!(seen.len(), 2, "a Thread that was used stays: {seen:?}");
    gone(&notes);
}

#[gpui_kit::test]
fn a_folder_opened_over_the_terminal_of_the_setting_replaces_it_with_a_terminal(cx: &mut TestAppContext) {
    let notes = a_folder("terminal");
    let (_guard, handle, workspace) = opened(cx, Some(NewTabOpens::Terminal), &[("Alpha", crate::testkit::PROGRAM_HERE)]);
    let terminal = first_terminal(&workspace, cx);
    cx.update(|cx| terminal.update(cx, |terminal, _| terminal.process = Some("zsh".to_string())));
    start(cx, handle, &workspace, &notes);
    let seen = tabs(&workspace, cx);
    assert_eq!(seen, vec![(Some(notes.clone()), false)], "as before: a plain shell goes, and the folder is a plain shell");
    gone(&notes);
}
