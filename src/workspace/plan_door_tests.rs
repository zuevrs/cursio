//! `Implement in a new Thread` (`chat_ui::plan_door`), the window's side: a new tab with a Thread of the same agent in the same folder as the one that holds the plan,
//! the plan in its field as words that were typed, nothing said to the agent, and the Thread that held the plan as it was. The windows are GPUI's test platform
//! whose session is closed: nothing is spawned, and the agents of the catalogue are the config's own (`sh` is on every machine).

use super::first_thread_tests::opened;
use super::*;
use crate::chat::{AskKind, Detail, Event as Said, How, Shape};
use crate::config::NewTabOpens;
use crate::testkit::PROGRAM_HERE;
use gpui_kit::{AnyWindowHandle, TestAppContext};

const PLAN: &str = "1. Read `src/parse.rs`\n2. Split `parse` in two";
const DRAFT: &str = "Implement this plan:\n\n1. Read `src/parse.rs`\n2. Split `parse` in two";

/// A folder of its own in the temp folder, called `Parser`. The folder that holds it is the one to remove (`gone`).
fn a_folder(name: &str) -> PathBuf {
    let base = crate::os_fs::canonical(std::env::temp_dir()).unwrap_or_else(|_| std::env::temp_dir());
    let parser = base.join(format!("cursio-plan-door-{}-{name}", std::process::id())).join("Parser");
    std::fs::create_dir_all(&parser).expect("a folder");
    parser
}

fn gone(parser: &Path) {
    let _ = std::fs::remove_dir_all(parser.parent().expect("a folder that holds it"));
}

/// What a Thread has heard when it asked to approve a plan, was answered, and ended its turn.
fn a_decided_plan() -> Vec<Said> {
    vec![
        Said::User { text: "plan it".into(), queued: false, files: Vec::new() },
        Said::Started,
        Said::Ask {
            id: 1,
            what: AskKind::Permission,
            title: "Approve Plan".into(),
            details: vec![Detail::Output(PLAN.into())],
            offers: vec!["Yes, and manually approve edits".into(), "No, keep planning".into()],
            shape: Shape { call: Some("plan-1".into()), ways: vec!["allow_once".into(), "reject_once".into()], plan: Some(PLAN.into()), ..Default::default() },
        },
        Said::Answered { id: 1, label: Some("No, keep planning".into()), ok: false },
        Said::Done { how: How::Fine, words: "done".into(), secs: 3 },
    ]
}

/// A second tab: a Thread of Beta in `folder`, started as a person starts one with the agent they chose, that has heard a plan. Alpha, the first tab's agent and the
/// config's default, is not the agent that the new Thread of the door must be with.
fn beta_with_a_plan(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, folder: &Path) -> PaneId {
    let folder = folder.to_path_buf();
    let pane = handle
        .update(cx, |_, window, cx| {
            workspace.update(cx, |ws, cx| {
                let entry = crate::catalogue::merged(&ws.config).entries.iter().find(|entry| entry.name == "Beta").cloned().expect("Beta is in the catalogue");
                let line = entry.start_line();
                ws.start_thread_tab(Some(folder), &entry, line, window, cx)
            })
        })
        .expect("the window is open")
        .expect("a Thread of Beta opens");
    let events = a_decided_plan();
    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&pane].terminal.clone();
        terminal.update(cx, |terminal, cx| terminal.hears(&events, cx));
    });
    pane
}

fn implement(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, from: PaneId) {
    handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.implement_plan_in_new_thread(from, DRAFT.to_string(), window, cx))).expect("the window is open");
}

/// What a pane is: the agent of its Thread, its folder, how many rows it holds, the line typed into its shell, and what is in its field.
struct Seen {
    who: Option<String>,
    cwd: Option<PathBuf>,
    rows: usize,
    line: Option<String>,
    draft: Option<String>,
}

fn seen(workspace: &Entity<Workspace>, pane: PaneId, cx: &mut TestAppContext) -> Seen {
    cx.update(|cx| {
        let held = &workspace.read(cx).panes[&pane];
        let terminal = held.terminal.read(cx);
        let log = terminal.chat();
        Seen {
            who: log.map(|log| log.who.clone()),
            cwd: terminal.cwd.clone(),
            rows: log.map_or(0, |log| log.items.len()),
            line: terminal.initial_command().map(str::to_string),
            draft: held.chat.as_ref().map(|chat| chat.read(cx).draft(cx)),
        }
    })
}

fn tab_count(workspace: &Entity<Workspace>, cx: &mut TestAppContext) -> usize {
    cx.update(|cx| workspace.read(cx).tabs.len())
}

/// The pane of the tab that is in front.
fn front(workspace: &Entity<Workspace>, cx: &mut TestAppContext) -> PaneId {
    cx.update(|cx| {
        let ws = workspace.read(cx);
        ws.tabs[ws.active].focused
    })
}

#[gpui_kit::test]
fn implement_opens_a_new_tab_with_the_same_agent_in_the_same_folder_and_the_plan_in_its_field_and_says_nothing(cx: &mut TestAppContext) {
    let folder = a_folder("opens");
    let (_guard, handle, workspace) = opened(cx, Some(NewTabOpens::Thread), &[("Alpha", PROGRAM_HERE), ("Beta", PROGRAM_HERE)]);
    let beta = beta_with_a_plan(cx, handle, &workspace, &folder);
    let (tabs, old) = (tab_count(&workspace, cx), seen(&workspace, beta, cx));
    assert_eq!(old.who.as_deref(), Some("Beta"), "the Thread that holds the plan is with Beta, which is not the default agent");
    assert_eq!(old.draft.as_deref(), Some(""), "and its field is empty");

    implement(cx, handle, &workspace, beta);

    assert_eq!(tab_count(&workspace, cx), tabs + 1, "one tab more");
    let new_pane = front(&workspace, cx);
    assert_ne!(new_pane, beta, "the new Thread is in front, in a tab of its own");
    let new = seen(&workspace, new_pane, cx);
    assert_eq!(new.who.as_deref(), Some("Beta"), "the same agent as the Thread that held the plan, not the one that the settings name");
    assert_eq!(new.cwd.as_deref(), Some(folder.as_path()), "in the same folder");
    assert!(new.line.is_some_and(|line| line.contains("acp --name \"Beta\"")), "its agent is started through the chat, as the plus starts one");
    assert_eq!(new.rows, 0, "nothing is said in it: the plan waits in the field for the person to send it");
    assert_eq!(new.draft.as_deref(), Some(DRAFT), "the plan, under the line that says what it is for");

    let after = seen(&workspace, beta, cx);
    assert_eq!((after.rows, after.draft.as_deref()), (old.rows, Some("")), "the Thread that held the plan keeps its rows and says nothing: no row, no note, no draft");
    gone(&folder);
}

#[gpui_kit::test]
fn a_pane_that_is_no_thread_opens_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = opened(cx, Some(NewTabOpens::Terminal), &[("Alpha", PROGRAM_HERE)]);
    let shell = front(&workspace, cx);
    implement(cx, handle, &workspace, shell);
    assert_eq!(tab_count(&workspace, cx), 1, "a shell has no plan and no agent to start again");
}

#[gpui_kit::test]
fn a_folder_that_is_gone_opens_nothing(cx: &mut TestAppContext) {
    let folder = a_folder("gone");
    let (_guard, handle, workspace) = opened(cx, Some(NewTabOpens::Thread), &[("Alpha", PROGRAM_HERE), ("Beta", PROGRAM_HERE)]);
    let beta = beta_with_a_plan(cx, handle, &workspace, &folder);
    gone(&folder);
    let tabs = tab_count(&workspace, cx);
    implement(cx, handle, &workspace, beta);
    assert_eq!(tab_count(&workspace, cx), tabs, "the agent is not started in a folder that is not there; the window says so");
    assert_eq!(seen(&workspace, beta, cx).draft.as_deref(), Some(""), "and the plan is not put anywhere else");
}

#[gpui_kit::test]
fn implement_with_another_agent_opens_a_thread_of_that_agent_in_the_same_folder_with_the_plan_in_its_field_and_says_nothing(cx: &mut TestAppContext) {
    let folder = a_folder("other");
    let (_guard, handle, workspace) = opened(cx, Some(NewTabOpens::Thread), &[("Alpha", PROGRAM_HERE), ("Beta", PROGRAM_HERE)]);
    let beta = beta_with_a_plan(cx, handle, &workspace, &folder);
    let (tabs, old) = (tab_count(&workspace, cx), seen(&workspace, beta, cx));
    handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.implement_plan_with_agent(beta, "alpha".to_string(), DRAFT.to_string(), window, cx))).expect("the window is open");

    assert_eq!(tab_count(&workspace, cx), tabs + 1, "one tab more");
    let new_pane = front(&workspace, cx);
    assert_ne!(new_pane, beta, "the new Thread is in front, in a tab of its own");
    let new = seen(&workspace, new_pane, cx);
    assert_eq!(new.who.as_deref(), Some("Alpha"), "the agent that was chosen in the arrow, not the one that holds the plan");
    assert_eq!(new.cwd.as_deref(), Some(folder.as_path()), "in the same folder");
    assert!(new.line.is_some_and(|line| line.contains("acp --name \"Alpha\"")), "its agent is started through the chat, as the plus starts one");
    assert_eq!(new.rows, 0, "nothing is said in it: the plan waits in the field for the person to send it");
    assert_eq!(new.draft.as_deref(), Some(DRAFT), "the plan, under the line that says what it is for");
    let after = seen(&workspace, beta, cx);
    assert_eq!((after.rows, after.draft.as_deref()), (old.rows, Some("")), "the Thread that held the plan keeps its rows and says nothing");
    gone(&folder);
}

#[gpui_kit::test]
fn implement_with_the_agent_that_holds_the_plan_is_the_same_act_as_the_button_and_an_id_that_is_no_agent_opens_nothing(cx: &mut TestAppContext) {
    let folder = a_folder("same");
    let (_guard, handle, workspace) = opened(cx, Some(NewTabOpens::Thread), &[("Alpha", PROGRAM_HERE), ("Beta", PROGRAM_HERE)]);
    let beta = beta_with_a_plan(cx, handle, &workspace, &folder);
    let tabs = tab_count(&workspace, cx);
    handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.implement_plan_with_agent(beta, "no-such-agent".to_string(), DRAFT.to_string(), window, cx))).expect("the window is open");
    assert_eq!(tab_count(&workspace, cx), tabs, "an id that no row of the catalogue has opens nothing");
    handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.implement_plan_with_agent(beta, "beta".to_string(), DRAFT.to_string(), window, cx))).expect("the window is open");
    assert_eq!(tab_count(&workspace, cx), tabs + 1, "the agent of the Thread that holds the plan: one tab more");
    let new = seen(&workspace, front(&workspace, cx), cx);
    assert_eq!((new.who.as_deref(), new.draft.as_deref()), (Some("Beta"), Some(DRAFT)), "a Thread of the same agent, as the button opens it");
    gone(&folder);
}
