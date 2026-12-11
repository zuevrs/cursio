//! What a door of a Thread, or of an agent's own screen, asks of the page of one agent (`SettingsView::show_agent`, `agent_page_thread`): the page of THAT agent, picked and read again,
//! and what the page says when it was opened from a Thread of that agent (`A Thread that runs keeps what it began with.`). The window that opens Settings over a Thread is
//! `workspace::agent_page_doors_tests`; the four doors that end there are in `chat_ui::window_tests::agent_sheet_doors` and `workspace::agent_door_tests`. Each window has the files of
//! the agents in a home of the test's own: nothing of this computer's agents is read, written or run.

use super::agent_page::{pick, the_page};
use super::*;
use crate::vendors::VendorId;
use std::path::Path;

fn names(boxes: &Drawn) -> Vec<&String> {
    boxes.0.keys().collect()
}

/// The line of the dump that begins with these words, without its indent.
fn line_of(seen: &str, start: &str) -> String {
    seen.lines().map(str::trim).find(|line| line.starts_with(start)).unwrap_or_default().to_string()
}

fn write_in(home: &Path, file: &str, text: &str) {
    let path = home.join(file);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

/// What the window does for a door: the agent is asked for, and a frame is drawn.
fn show(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, vendor: VendorId) -> Drawn {
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.show_agent(vendor, window, cx))).expect("the window is open");
    drawn(cx, handle)
}

/// What the window tells the page of the Thread in front (none over an agent's own screen), and a frame is drawn.
fn told_thread(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, vendor: Option<VendorId>) -> Drawn {
    cx.update(|cx| view.update(cx, |view, cx| view.agent_page_thread(vendor.map(|vendor| (vendor, Vec::new())), cx)));
    drawn(cx, handle)
}

#[gpui_kit::test]
fn a_door_picks_the_agent_it_was_pressed_for_and_reads_its_files_again_each_time_it_is_pressed(cx: &mut TestAppContext) {
    let (_guard, handle, view, home) = the_page(cx, "agent-page-doors-show", &[]);
    write_in(&home, ".codex/config.toml", "approval_policy = \"never\"\n");
    // Another agent's page was in front; the door for Codex puts Codex's in its place, with its file as it is.
    pick(cx, handle, "claude");
    let boxes = show(cx, handle, &view, VendorId::Codex);
    let seen = said(cx, &view);
    assert!(seen.contains("    picked: codex | "), "{seen}");
    assert!(boxes.has("agent-page-frame-starts"), "the page of Codex is drawn: {:?}", names(&boxes));
    assert!(line_of(&seen, "start approval:").starts_with("start approval: Never | "), "{seen}");
    // The person changed the file since; the door pressed once more is a new look at it. Mended to the new fact (the calm list): the list is not drawn over the page of an agent, so there is no
    // press on the row of the agent that is picked; the way back and a press on its line is a new look too, as the door is.
    write_in(&home, ".codex/config.toml", "approval_policy = \"on-request\"\n");
    show(cx, handle, &view, VendorId::Codex);
    assert!(line_of(&said(cx, &view), "start approval:").starts_with("start approval: On request | "), "{}", said(cx, &view));
    write_in(&home, ".codex/config.toml", "approval_policy = \"never\"\n");
    pick(cx, handle, "codex");
    assert!(line_of(&said(cx, &view), "start approval:").starts_with("start approval: Never | "), "{}", said(cx, &view));
}

#[gpui_kit::test]
fn opened_from_a_thread_of_the_agent_the_page_says_that_a_thread_that_runs_keeps_what_it_began_with_and_says_it_once(cx: &mut TestAppContext) {
    let (_guard, handle, view, home) = the_page(cx, "agent-page-doors-kept", &[]);
    write_in(&home, ".codex/config.toml", "approval_policy = \"never\"\n");
    // From no Thread (the page was opened from Settings itself) the sentence is not said: there is no Thread whose chips could stand against a value.
    let boxes = pick(cx, handle, "claude");
    assert!(!boxes.has("agent-page-starts-note") && !boxes.has("agent-page-starts-kept"), "{:?}", names(&boxes));
    // From a Thread of Claude Code the page says it in a line of its own under the rows.
    let boxes = told_thread(cx, handle, &view, Some(VendorId::Claude));
    assert!(boxes.has("agent-page-starts-kept"), "{:?}", names(&boxes));
    // The Thread is another agent's: what it keeps is no word of this page.
    let boxes = told_thread(cx, handle, &view, Some(VendorId::Codex));
    assert!(!boxes.has("agent-page-starts-kept"), "a Thread of Codex says nothing on the page of Claude Code: {:?}", names(&boxes));
    // Over an agent's own screen there is no Thread: the page forgets the one that it had.
    told_thread(cx, handle, &view, Some(VendorId::Claude));
    let boxes = told_thread(cx, handle, &view, None);
    assert!(!boxes.has("agent-page-starts-kept"), "{:?}", names(&boxes));
    // Codex's own note already says it, for a model that is given at the start while its approval is saved in the file, so the page does not say it twice.
    told_thread(cx, handle, &view, Some(VendorId::Codex));
    let boxes = pick(cx, handle, "codex");
    assert!(boxes.has("agent-page-starts-note") && !boxes.has("agent-page-starts-kept"), "{:?}", names(&boxes));
    assert!(said(cx, &view).contains("A Thread that runs keeps what it began with.\n"), "{}", said(cx, &view));
}
