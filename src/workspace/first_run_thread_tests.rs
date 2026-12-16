//! The first run's own Thread (`Workspace::start_first_thread`): the agent that the card chose, in the folder that the person picked or where a new Thread opens, with its field ready and nothing
//! sent. The agent is the card's and no other (not the one that a New Thread takes, not the first that is ready, not a Terminal), a program that is gone since the card chose it opens nothing and
//! says so, and so does a folder that is gone. The first tab goes with the Thread only while it is what opening Cursio made. A window of GPUI's test platform holds a workspace whose panes are
//! stand-ins (nothing is spawned), and no program is looked for on any path (`NoProgramsOnPath`), so the agents that are here are the ones that each test says.

use super::profile_tab::NoProgramsOnPath;
use super::start_in_folder_tests::{Cwd, a_folder, gone, scene, tabs};
use super::*;
use crate::welcome::Agent;
use gpui_kit::{AnyWindowHandle, TestAppContext};

/// What the shell found when Claude Code and Codex are both here (their own programs, and `npx` for the adapters that their Threads run through).
const BOTH: &[&str] = &["claude", "codex", "npx"];

fn here(cx: &mut TestAppContext, workspace: &Entity<Workspace>, programs: &[&str]) {
    let programs: Vec<String> = programs.iter().map(|program| program.to_string()).collect();
    workspace.update(cx, |ws, _| ws.found = programs.into_iter().collect());
}

fn first_thread(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, agent: Agent, folder: Option<&Path>) {
    let folder = folder.map(Path::to_path_buf);
    handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.start_first_thread(agent, folder, window, cx))).expect("the window is open");
}

/// What the Thread in front says it is with, where it works and whether anything was said in it or in its field.
struct Thread {
    who: String,
    cwd: String,
    said: bool,
    field: String,
}

fn front(workspace: &Entity<Workspace>, cx: &mut TestAppContext) -> Option<Thread> {
    cx.update(|cx| {
        let ws = workspace.read(cx);
        let pane = ws.panes.get(&ws.tabs[ws.active].focused)?;
        let log = pane.terminal.read(cx).chat()?;
        Some(Thread {
            who: log.who.clone(),
            cwd: log.cwd.clone(),
            said: log.early_words.is_some() || log.working.is_some(),
            field: pane.chat.as_ref().map(|chat| chat.read(cx).draft(cx)).unwrap_or_default(),
        })
    })
}

fn note_of_front(workspace: &Entity<Workspace>, cx: &mut TestAppContext) -> Option<String> {
    cx.update(|cx| {
        let ws = workspace.read(cx);
        ws.panes.get(&ws.tabs[ws.active].focused).and_then(|pane| pane.note.as_ref().map(|note| note.text.clone()))
    })
}

#[gpui_kit::test]
fn the_thread_is_with_the_agent_that_was_chosen_in_the_folder_that_was_picked_and_its_field_is_the_persons(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let notes = a_folder("first-thread");
    // Claude Code is here too, and is the one that a New Thread would take: it is not the one that was chosen.
    for (agent, name) in [(Agent::Codex, "Codex"), (Agent::Claude, "Claude Code")] {
        let ((_guard, handle, workspace), told) = scene(cx, notes.parent().expect("a parent"), Some("zsh"), Cwd::Home, 0);
        here(cx, &workspace, BOTH);
        first_thread(cx, handle, &workspace, agent, Some(&notes));
        assert_eq!(tabs(&workspace, cx), 1, "{name}: the Thread is the only tab, and the Terminal in the home folder that nobody used is gone");
        let thread = front(&workspace, cx).unwrap_or_else(|| panic!("{name}: the tab in front is a Thread"));
        assert_eq!(crate::vendors::by_name(&thread.who), Some(agent.id()), "{name}: the Thread is with {:?}", thread.who);
        assert_eq!(thread.cwd, notes.to_string_lossy(), "{name}: in the folder that was picked");
        assert!(!thread.said && thread.field.is_empty(), "{name}: nothing is said for the person and nothing is in the field");
        assert!(told.borrow().is_empty(), "{name}: {:?}", told.borrow());
        // The field is the person's: what they type is there.
        let chat = cx.update(|cx| workspace.read(cx).panes[&workspace.read(cx).tabs[workspace.read(cx).active].focused].chat.clone()).expect("the Thread has its view");
        handle.update(cx, |_, window, cx| chat.update(cx, |chat, cx| chat.type_text("hello", window, cx))).expect("the window is open");
        assert_eq!(cx.update(|cx| chat.read(cx).draft(cx)), "hello", "{name}");
    }
    gone(&notes);
}

#[gpui_kit::test]
fn the_agent_that_was_chosen_is_not_swapped_for_the_one_that_a_new_thread_takes(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let notes = a_folder("no-swap");
    let ((_guard, handle, workspace), _told) = scene(cx, notes.parent().expect("a parent"), Some("zsh"), Cwd::Home, 0);
    here(cx, &workspace, BOTH);
    // The window's settings and its memory both say Claude Code, and the person chose Codex.
    workspace.update(cx, |ws, _| ws.config.default_chat_agent = Some("Claude Code".to_string()));
    first_thread(cx, handle, &workspace, Agent::Codex, Some(&notes));
    let thread = front(&workspace, cx).expect("a Thread");
    assert_eq!(crate::vendors::by_name(&thread.who), Some(Agent::Codex.id()), "{:?}", thread.who);
    gone(&notes);
}

#[gpui_kit::test]
fn with_no_folder_the_thread_opens_where_a_new_thread_opens_with_the_agent_that_was_chosen(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let notes = a_folder("no-folder");
    let ((_guard, handle, workspace), told) = scene(cx, notes.parent().expect("a parent"), Some("zsh"), Cwd::Home, 0);
    here(cx, &workspace, BOTH);
    first_thread(cx, handle, &workspace, Agent::Codex, None);
    assert_eq!(tabs(&workspace, cx), 1);
    let thread = front(&workspace, cx).expect("a Thread");
    assert_eq!(crate::vendors::by_name(&thread.who), Some(Agent::Codex.id()), "{:?}", thread.who);
    assert!(told.borrow().is_empty(), "{:?}", told.borrow());
    gone(&notes);
}

#[gpui_kit::test]
fn an_agent_that_is_gone_since_the_card_chose_it_opens_nothing_and_is_told_in_one_line(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let notes = a_folder("vanished");
    let ((_guard, handle, workspace), _told) = scene(cx, notes.parent().expect("a parent"), Some("zsh"), Cwd::Home, 0);
    // Only Claude Code is here now: Codex went, and the first ready agent is no stand-in for it.
    here(cx, &workspace, &["claude", "npx"]);
    first_thread(cx, handle, &workspace, Agent::Codex, Some(&notes));
    assert_eq!(tabs(&workspace, cx), 1, "nothing opened, so nothing goes: a person is never left with no tab");
    assert!(front(&workspace, cx).is_none(), "the Terminal stays, and no Thread of another agent is in its place");
    assert_eq!(note_of_front(&workspace, cx).as_deref(), Some("Codex is not installed here"));
    gone(&notes);
}

#[gpui_kit::test]
fn a_folder_that_is_gone_opens_nothing_and_says_so(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let notes = a_folder("folder-gone");
    let missing = notes.join("not-here");
    let ((_guard, handle, workspace), told) = scene(cx, notes.parent().expect("a parent"), Some("zsh"), Cwd::Home, 0);
    here(cx, &workspace, BOTH);
    first_thread(cx, handle, &workspace, Agent::Codex, Some(&missing));
    assert_eq!(tabs(&workspace, cx), 1);
    assert!(front(&workspace, cx).is_none(), "no Thread opened");
    let told = told.borrow().clone();
    assert!(matches!(told.as_slice(), [one] if one.ends_with("is not there any more.")), "{told:?}");
    gone(&notes);
}

#[gpui_kit::test]
fn a_first_tab_that_was_used_stays_and_so_does_every_other_pane(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let notes = a_folder("stays");
    let elsewhere = notes.parent().expect("a parent").to_path_buf();
    let cases: [(&str, Option<&str>, Cwd, usize); 3] = [
        ("a program is running in it", Some("claude"), Cwd::Home, 0),
        ("the shell was taken to another folder", Some("zsh"), Cwd::Is(Some(elsewhere)), 0),
        ("it is not the only tab", Some("zsh"), Cwd::Home, 1),
    ];
    for (what, process, cwd, more) in cases {
        let ((_guard, handle, workspace), _told) = scene(cx, notes.parent().expect("a parent"), process, cwd, more);
        here(cx, &workspace, BOTH);
        first_thread(cx, handle, &workspace, Agent::Codex, Some(&notes));
        assert_eq!(tabs(&workspace, cx), more + 2, "{what}: the tab stays and the Thread is a new one");
        let thread = front(&workspace, cx).unwrap_or_else(|| panic!("{what}: the Thread is in front"));
        assert_eq!(thread.cwd, notes.to_string_lossy(), "{what}");
    }
    gone(&notes);
}

#[gpui_kit::test]
fn the_window_of_another_computer_opens_nothing_here(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let notes = a_folder("elsewhere");
    let ((_guard, handle, workspace), _told) = scene(cx, notes.parent().expect("a parent"), Some("zsh"), Cwd::Home, 0);
    here(cx, &workspace, BOTH);
    workspace.update(cx, |ws, _| ws.machine = Some("elsewhere".to_string()));
    first_thread(cx, handle, &workspace, Agent::Codex, Some(&notes));
    assert_eq!(tabs(&workspace, cx), 1, "the agents and the folders of this Mac are not those of the window's Computer");
    assert!(front(&workspace, cx).is_none());
    gone(&notes);
}
