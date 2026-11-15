//! The Run button of a block of shell, the window's side (`chat_ui::run_block`): a new Terminal tab in the folder of the Thread that holds the block, the lines of the block typed
//! into its shell each ended by Return, the Thread as it was, and nothing opened where the folder is gone or the pane is not there. The windows are GPUI's test platform whose
//! session is closed: nothing is spawned, and the agents of the catalogue are the config's own (`sh` is on every machine).

use super::first_thread_tests::opened;
use super::*;
use crate::config::NewTabOpens;
use crate::testkit::PROGRAM_HERE;
use gpui_kit::{AnyWindowHandle, TestAppContext};

const LINES: &str = "ls\recho all done\r";

/// A folder of its own in the temp folder, called `Parser`. The folder that holds it is the one to remove (`gone`).
fn a_folder(name: &str) -> PathBuf {
    let base = crate::os_fs::canonical(std::env::temp_dir()).unwrap_or_else(|_| std::env::temp_dir());
    let parser = base.join(format!("cursio-block-run-{}-{name}", std::process::id())).join("Parser");
    std::fs::create_dir_all(&parser).expect("a folder");
    parser
}

fn gone(parser: &Path) {
    let _ = std::fs::remove_dir_all(parser.parent().expect("a folder that holds it"));
}

/// A second tab: a Thread of Beta in `folder`, started as a person starts one with the agent they chose.
fn a_thread_in(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, folder: &Path) -> PaneId {
    let folder = folder.to_path_buf();
    handle
        .update(cx, |_, window, cx| {
            workspace.update(cx, |ws, cx| {
                let entry = crate::catalogue::merged(&ws.config).entries.iter().find(|entry| entry.name == "Beta").cloned().expect("Beta is in the catalogue");
                let line = entry.start_line();
                ws.start_thread_tab(Some(folder), &entry, line, window, cx)
            })
        })
        .expect("the window is open")
        .expect("a Thread of Beta opens")
}

fn run(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, from: PaneId) {
    handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.run_block_in_terminal(from, LINES.to_string(), window, cx))).expect("the window is open");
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

/// A pane's folder, the line typed into its shell, whether it is a Thread, and how many rows its Thread holds.
fn seen(workspace: &Entity<Workspace>, pane: PaneId, cx: &mut TestAppContext) -> (Option<PathBuf>, Option<String>, bool, usize) {
    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&pane].terminal.read(cx);
        (terminal.cwd.clone(), terminal.initial_command().map(str::to_string), terminal.chat().is_some(), terminal.chat().map_or(0, |log| log.items.len()))
    })
}

#[gpui_kit::test]
fn a_press_opens_a_terminal_tab_in_the_threads_folder_with_the_lines_typed_and_the_thread_is_as_it_was(cx: &mut TestAppContext) {
    let folder = a_folder("opens");
    let (_guard, handle, workspace) = opened(cx, Some(NewTabOpens::Thread), &[("Alpha", PROGRAM_HERE), ("Beta", PROGRAM_HERE)]);
    let thread = a_thread_in(cx, handle, &workspace, &folder);
    let (tabs, old) = (tab_count(&workspace, cx), seen(&workspace, thread, cx));
    assert!(old.2, "the pane that holds the block is a Thread");

    run(cx, handle, &workspace, thread);

    assert_eq!(tab_count(&workspace, cx), tabs + 1, "one tab more");
    let new_pane = front(&workspace, cx);
    assert_ne!(new_pane, thread, "the new tab is in front, a tab of its own");
    let (cwd, line, is_thread, _) = seen(&workspace, new_pane, cx);
    assert_eq!(cwd.as_deref(), Some(folder.as_path()), "in the folder of the Thread");
    assert_eq!(line.as_deref(), Some(LINES), "with the lines typed into its shell, each ended by Return");
    assert!(!is_thread, "a Terminal, not a Thread: the block is for a shell");
    assert_eq!(seen(&workspace, thread, cx), old, "the Thread that holds the block is as it was: its folder, its rows");
    gone(&folder);
}

#[gpui_kit::test]
fn a_folder_that_is_gone_opens_nothing(cx: &mut TestAppContext) {
    let folder = a_folder("gone");
    let (_guard, handle, workspace) = opened(cx, Some(NewTabOpens::Thread), &[("Alpha", PROGRAM_HERE), ("Beta", PROGRAM_HERE)]);
    let thread = a_thread_in(cx, handle, &workspace, &folder);
    gone(&folder);
    let tabs = tab_count(&workspace, cx);
    run(cx, handle, &workspace, thread);
    assert_eq!(tab_count(&workspace, cx), tabs, "a shell is not opened in a folder that is not there; the window says so");
}

#[gpui_kit::test]
fn a_pane_that_is_not_there_opens_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = opened(cx, Some(NewTabOpens::Terminal), &[("Alpha", PROGRAM_HERE)]);
    let tabs = tab_count(&workspace, cx);
    run(cx, handle, &workspace, 9_999);
    assert_eq!(tab_count(&workspace, cx), tabs, "the Thread that asked is gone: nothing is typed anywhere");
}
