//! The folders that a Thread was started with besides its own (`Add folder…`, `add_folder.rs`) are read back from the line that started it and kept by that pane alone (`Terminal::given_folders`, `given_folders.rs`),
//! so that the head and the tip of its path can name them: the Thread that begins after the folders were chosen has them, the Thread after that has none, and neither has a Thread of another agent or one that
//! goes back to an older session. The windows are GPUI's test platform whose session is closed: nothing is spawned.

use super::thread_export_tests::{a_terminal_and_a_thread, hears, show};
use super::*;
use crate::chat::Event;
use gpui_kit::{AnyWindowHandle, TestAppContext};

/// The line that starts a Thread of `agent` as the catalogue writes it.
fn start_line(agent: &str) -> String {
    let command = crate::agents::chat_command_of(agent).unwrap_or_else(|| panic!("{agent} has a chat"));
    format!("\"$CURSIO_BIN\" acp --name \"{agent}\" -- {command}")
}

/// A new tab that begins the Thread that `line` starts, and its pane.
fn begins(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, line: &str) -> PaneId {
    let line = line.to_string();
    handle
        .update(cx, |_, window, cx| {
            workspace.update(cx, |ws, cx| {
                ws.open_tab(Some(std::env::temp_dir()), Some(line), window, cx);
                ws.tabs[ws.active].focused
            })
        })
        .expect("the window is open")
}

fn given(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId) -> Vec<PathBuf> {
    cx.update(|cx| workspace.read(cx).panes[&pane].terminal.read(cx).given_folders.clone())
}

#[gpui_kit::test]
fn the_thread_that_begins_after_the_folders_were_chosen_has_them_and_the_one_after_it_has_none(cx: &mut TestAppContext) {
    let (_guard, handle, workspace, _terminal, thread) = a_terminal_and_a_thread(cx);
    show(cx, handle, &workspace, 1);
    hears(cx, &workspace, thread, vec![Event::Reset, Event::Hello { who: "Claude Code".into(), cwd: "/w".into(), ready: true, session: Some("s-given".into()) }]);
    let (docs, tools) = (crate::testkit::scratch::fresh("given-docs"), crate::testkit::scratch::fresh("given-tools"));
    cx.update(|cx| workspace.update(cx, |ws, cx| ws.folders_chosen(thread, crate::sessions::Product::Claude, vec![docs.clone(), tools.clone()], cx)));
    assert!(given(cx, &workspace, thread).is_empty(), "the Thread that is open is not given them: it says that they are for the next one");
    // An older session, and another agent's Thread, are not the next Thread of this agent: they have none, and the folders wait.
    let resumed = begins(cx, handle, &workspace, &format!("{} --resume abc", start_line("Claude Code")));
    assert!(given(cx, &workspace, resumed).is_empty());
    let other = begins(cx, handle, &workspace, &start_line("Codex"));
    assert!(given(cx, &workspace, other).is_empty());
    let first = begins(cx, handle, &workspace, &start_line("Claude Code"));
    assert_eq!(given(cx, &workspace, first), [docs, tools], "the Thread that the folders were for knows them, in the order they were chosen");
    let second = begins(cx, handle, &workspace, &start_line("Claude Code"));
    assert!(given(cx, &workspace, second).is_empty(), "and they are gone with that Thread: the next one has to be asked again");
    assert_eq!(given(cx, &workspace, first).len(), 2, "while the Thread that has them keeps them");
}

#[gpui_kit::test]
fn a_pane_that_is_no_chat_of_cursios_has_no_folders_whatever_its_line_says(cx: &mut TestAppContext) {
    let (_guard, handle, workspace, terminal, _thread) = a_terminal_and_a_thread(cx);
    assert!(given(cx, &workspace, terminal).is_empty());
    let plain = begins(cx, handle, &workspace, "claude --add-dir /w/docs");
    assert!(given(cx, &workspace, plain).is_empty(), "a flag typed into a shell is no folder that Cursio gave a Thread");
}
