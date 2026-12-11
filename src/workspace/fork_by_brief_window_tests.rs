//! A fork of an agent that has no fork of its own (`handoff::fork_by_brief`): the menu of its pane and the row of its session say Fork, and the fork is a new tab of the same agent that
//! begins from a brief of the session, as a hand-off to another agent does, with the old session left as it was.
//!
//! Nothing here starts an agent: the catalogue is the test's own, each Thread is told what a session would tell it, and the new tab of a test window has no program under it.

use super::door_tests::{quiet_workspace, tab_of};
use super::fork_carry_window_tests::{PANE, after_a_turn};
use super::limit_continue_window_tests::no_accounts;
use super::popover_kit::window;
use super::*;
use crate::chat::{Event, Item};
use crate::sessions::{Past, Product};
use crate::testkit::steps::settle;
use gpui_kit::TestAppContext;
use std::cell::RefCell;
use std::rc::Rc;

fn agent(name: &str, command: &str) -> Agent {
    Agent { name: name.to_string(), command: command.to_string(), listed: true, twin: None }
}

/// The agents that can be started: Claude Code and Codex, pi, whose Thread here says nothing of forking, and Gemini CLI, which cannot fork a session over its protocol or on its screen.
// Mended to the new fact: pi forks on its own screen now (`pi --fork ID`, its card), so the row of a pi session that is over has a Fork of its own and is no longer one that is read for a brief;
// Gemini CLI, whose card has no way to fork, is the agent of the rows below. pi stays for its Threads, which fork only where they say they can.
fn catalogue() -> Vec<Agent> {
    vec![
        agent("Claude Code", "\"$CURSIO_BIN\" acp --name \"Claude Code\" -- claude"),
        agent("Codex", "codex"),
        agent("pi", "\"$CURSIO_BIN\" acp --name \"pi\" -- pi"),
        agent("Gemini CLI", "\"$CURSIO_BIN\" acp --name \"Gemini CLI\" -- gemini --acp"),
    ]
}

fn hello(who: &str, cwd: &str, session: &str) -> Event {
    Event::Hello { who: who.into(), cwd: cwd.into(), ready: true, session: Some(session.into()) }
}

fn asked(text: &str) -> Event {
    Event::User { text: text.into(), queued: false, files: Vec::new() }
}

fn keys_of(lines: Vec<(String, String, super::handoff::Carry)>) -> Vec<String> {
    lines.into_iter().map(|(_, key, _)| key).collect()
}

#[gpui_kit::test]
fn a_thread_of_an_agent_that_cannot_fork_has_the_fork_line_once_something_was_said_in_it(cx: &mut TestAppContext) {
    let cwd = std::env::temp_dir().to_string_lossy().into_owned();
    let (_guard, _handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.candidates = catalogue();
        for (id, name) in [(91, "claude"), (92, "pi-quiet"), (93, "pi-said")] {
            tab_of(&mut ws, &[id], name, window, cx);
        }
        ws
    });
    cx.update(|cx| {
        let told = [
            (91, vec![Event::Reset, hello("Claude Code", &cwd, "sess-91"), Event::Forkable { can: true }, asked("Fix it")]),
            (92, vec![Event::Reset, hello("pi", &cwd, "sess-92")]),
            (93, vec![Event::Reset, hello("pi", &cwd, "sess-93"), asked("Fix it")]),
        ];
        for (id, events) in told {
            let terminal = workspace.read(cx).panes[&id].terminal.clone();
            terminal.update(cx, |terminal, cx| terminal.hears(&events, cx));
        }
    });
    cx.run_until_parked();
    cx.update(|cx| {
        let ws = workspace.read(cx);
        assert_eq!(keys_of(ws.carry_lines(91, cx)), ["fork"], "an agent that forks keeps its line");
        assert!(ws.carry_lines(92, cx).is_empty(), "a Thread that nothing was said in has nothing to fork from");
        assert_eq!(keys_of(ws.carry_lines(93, cx)), ["fork"], "an agent that cannot fork has it once something was said");
        assert_eq!(ws.carry_lines(93, cx)[0].0, "Fork this session");
    });
    // An agent that is not in the catalogue cannot be started for a fork.
    workspace.update(cx, |ws, _| ws.candidates.retain(|agent| agent.name != "pi"));
    cx.update(|cx| assert!(workspace.read(cx).carry_lines(93, cx).is_empty(), "pi cannot be started here, so it is not forked"));
}

#[gpui_kit::test]
fn the_row_of_a_session_of_an_agent_that_cannot_fork_has_fork_where_its_file_is_here(cx: &mut TestAppContext) {
    let (_guard, _handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.candidates = catalogue();
        ws
    });
    cx.update(|cx| {
        let ws = workspace.read(cx);
        assert_eq!(keys_of(ws.row_carry_lines(Product::Gemini, "sess-1", true)), ["fork", "handoff"], "a file that is here is read for the brief of a fork too");
        assert!(ws.row_carry_lines(Product::Gemini, "sess-1", false).is_empty(), "a session whose file is not here has nothing to read a brief from");
        assert_eq!(keys_of(ws.row_carry_lines(Product::Pi, "sess-1", false)), ["fork"], "pi forks on its own screen and needs no file for it");
        assert_eq!(keys_of(ws.row_carry_lines(Product::Claude, "sess-1", false)), ["fork"], "an agent that forks needs no file for it");
        assert_eq!(keys_of(ws.row_carry_lines(Product::Cursor, "sess-1", true)), ["handoff"], "an agent that cannot be started here is not forked");
    });
}

#[gpui_kit::test]
fn the_fork_line_of_a_thread_that_cannot_fork_makes_a_new_tab_of_the_same_agent_from_what_was_said(cx: &mut TestAppContext) {
    let _store = no_accounts("fork-by-brief-pane");
    let scene = after_a_turn(cx, "fork-by-brief-pane", "Arithmetic", false);
    cx.update(|cx| scene.ws.update(cx, |ws, _| ws.candidates = catalogue()));
    let tabs_before = cx.update(|cx| scene.ws.read(cx).tabs.len());
    assert_eq!(cx.update(|cx| keys_of(scene.ws.read(cx).carry_lines(PANE, cx))), ["fork"], "the menu of its pane says Fork");
    cx.update_window(scene.handle, |_, window, cx| scene.ws.update(cx, |ws, cx| ws.fork_pane(PANE, window, cx))).unwrap();
    settle(cx, scene.handle);
    let (tabs, name, fork, rows) = cx.update(|cx| {
        let ws = scene.ws.read(cx);
        let fork = ws.tabs[ws.active].focused;
        let rows: Vec<String> = ws.panes[&fork].terminal.read(cx).chat().map(|log| log.items.iter().filter_map(|item| if let Item::User { text, .. } = item { Some(text.clone()) } else { None }).collect()).unwrap_or_default();
        (ws.tabs.len(), ws.tabs[ws.active].name.clone(), fork, rows)
    });
    assert_eq!(tabs, tabs_before + 1, "a tab of its own");
    assert_ne!(fork, PANE, "the fork is a pane of its own");
    assert_eq!(name.as_deref(), Some("thread (fork)"), "the tab says that it is a fork");
    assert!(rows.iter().any(|text| text == "17 times 23"), "it begins from what was said: {rows:?}");
}

#[gpui_kit::test]
fn the_row_of_a_session_whose_agent_cannot_fork_forks_from_a_brief_of_its_file(cx: &mut TestAppContext) {
    let folder = crate::testkit::scratch::fresh("fork-by-brief-row");
    let file = folder.join("gemini-session.jsonl");
    std::fs::write(
        &file,
        "{\"type\":\"message\",\"message\":{\"role\":\"user\",\"content\":\"Make the migration idempotent\"}}\n\
         {\"type\":\"message\",\"message\":{\"role\":\"assistant\",\"content\":[{\"type\":\"text\",\"text\":\"The migration now checks the column first.\"}]}}\n",
    )
    .unwrap();
    let (_guard, handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.candidates = catalogue();
        tab_of(&mut ws, &[91], "work", window, cx);
        ws
    });
    let told: Rc<RefCell<Vec<String>>> = Rc::default();
    let log = told.clone();
    let _listening = cx.update(|cx| {
        cx.subscribe(&workspace, move |_, event: &WorkspaceEvent, _| {
            if let WorkspaceEvent::Tell(words) = event {
                log.borrow_mut().push(words.clone());
            }
        })
    });
    let past = Past { product: Product::Gemini, id: "gemini-sess-1".into(), title: "Old work".into(), cwd: folder.clone(), at: std::time::SystemTime::now(), file: Some(file), archived: false, named: false };
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.fork_row(&past, window, cx))).unwrap();
    // The file is read out of the way of the window, and the tab is made when that is done.
    settle(cx, handle);
    settle(cx, handle);
    let (tabs, name) = cx.update(|cx| {
        let ws = workspace.read(cx);
        (ws.tabs.len(), ws.tabs[ws.active].name.clone())
    });
    assert_eq!((tabs, name.as_deref()), (2, Some("Old work (fork)")), "a new tab, called as a fork is");
    assert_eq!(told.borrow().as_slice(), ["Forked Gemini CLI into a new tab, from a brief of the session"], "said in the window's words, with no note in a conversation");
    // The brief is what the new agent is told to read: it was made of the file, and holds what was asked in it.
    let kept = std::fs::read_dir(crate::config::data_dir().join("handoffs")).into_iter().flatten().flatten().any(|entry| std::fs::read_to_string(entry.path()).is_ok_and(|text| text.contains("Make the migration idempotent")));
    assert!(kept, "a brief of the file is kept where the first message of the new agent points");
}

#[gpui_kit::test]
fn a_row_whose_file_is_not_here_says_so_and_opens_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.candidates = catalogue();
        tab_of(&mut ws, &[91], "work", window, cx);
        ws
    });
    let told: Rc<RefCell<Vec<String>>> = Rc::default();
    let log = told.clone();
    let _listening = cx.update(|cx| {
        cx.subscribe(&workspace, move |_, event: &WorkspaceEvent, _| {
            if let WorkspaceEvent::Tell(words) = event {
                log.borrow_mut().push(words.clone());
            }
        })
    });
    let past = Past { product: Product::Gemini, id: "gemini-sess-2".into(), title: "Gone".into(), cwd: std::env::temp_dir(), at: std::time::SystemTime::now(), file: None, archived: false, named: false };
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.fork_row(&past, window, cx))).unwrap();
    settle(cx, handle);
    assert_eq!(cx.update(|cx| workspace.read(cx).tabs.len()), 1, "no tab was opened");
    assert_eq!(told.borrow().len(), 1, "one line said why: {:?}", told.borrow());
}
