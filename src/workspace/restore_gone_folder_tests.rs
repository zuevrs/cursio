//! A pane that is brought back into a folder that is gone says so (b436, `fix146`). The server starts such a pane where it is itself, because a
//! pane that a window restores must come all the same (`server_restart_tests.rs` pins that for a restart); the window said nothing, so a shell
//! (or an agent that was to go on) began in a folder that was not the one the tab was named for, with no word of it. The window's other doors
//! that take a person to a folder (`reopen_closed_tab`, a session of the list, a Thread handed on) refuse with `X is not there any more`; a tab
//! that is restored cannot be refused, so its pane says the same on its screen, in the quiet line that a pane's notes are.

use super::door_tests::quiet_workspace;
use super::first_thread_tests::first_terminal;
use super::popover_kit::window;
use super::*;
use gpui_kit::TestAppContext;

const GONE: &str = "/nonexistent/cursio-b436/work";

/// The layout that a window saved with one tab, a shell in `cwd` (none: it was not told of a folder).
fn saved(cwd: Option<&str>) -> State {
    let text = serde_json::json!({
        "server_id": 4_000_000_036_u64,
        "active": 0,
        "tabs": [{ "root": { "leaf": { "pane": 1, "cwd": cwd } }, "focused": 1, "name": "work" }]
    })
    .to_string();
    serde_json::from_str(&text).expect("a layout this build reads")
}

/// What the first pane shows after a window for `machine` (none: this computer) restored `state` (its session is closed: the pane's own start
/// asks nothing of a server).
fn screen_after_restoring(state: State, machine: Option<&str>, cx: &mut TestAppContext) -> String {
    let (_guard, _handle, workspace) = window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.machine = machine.map(str::to_string);
        ws.persist = true;
        ws.restore(&state, window, cx);
        ws.save_task = None;
        ws.persist = false;
        ws
    });
    let terminal = first_terminal(&workspace, cx);
    cx.update(|cx| terminal.read(cx).screen_text())
}

#[gpui_kit::test]
fn a_pane_that_is_restored_into_a_folder_that_is_gone_says_so_on_its_screen(cx: &mut TestAppContext) {
    let screen = screen_after_restoring(saved(Some(GONE)), None, cx);
    assert!(screen.contains(&format!("{GONE} is not there any more")), "the pane says which folder: {screen:?}");
    assert!(screen.contains("started somewhere else"), "and that it began elsewhere: {screen:?}");
}

#[gpui_kit::test]
fn a_pane_that_is_restored_into_a_folder_that_is_there_or_into_none_says_nothing(cx: &mut TestAppContext) {
    let there = std::env::temp_dir().to_string_lossy().into_owned();
    for cwd in [Some(there.as_str()), None] {
        let screen = screen_after_restoring(saved(cwd), None, cx);
        assert!(!screen.contains("not there any more"), "{cwd:?} has nothing to say: {screen:?}");
    }
}

#[gpui_kit::test]
fn a_folder_of_another_computer_is_not_looked_for_on_this_one(cx: &mut TestAppContext) {
    // The folder is that computer's, and its shell says whether it is there (as every door of the window leaves it to).
    let screen = screen_after_restoring(saved(Some(GONE)), Some("devbox"), cx);
    assert!(!screen.contains("not there any more"), "{screen:?}");
}
