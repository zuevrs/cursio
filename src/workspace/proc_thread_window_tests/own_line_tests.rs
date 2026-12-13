//! What the agent keeps for itself is ONE line of the tray (b2648, his A1009: way A) and a word in none of the other three places that count a Thread's programs: the line of
//! its pane's menu, the card of the pane and the card of its tab say what a command left, as the tray's rows do (b2647), so that the four still say one number. The engine's
//! lists are told by hand; no program runs.

use super::*;
use crate::chat::Event;
use crate::running::{Left, StopState};

/// The program that a command left, and the second it began in.
const PROGRAM: i32 = 600;
const SINCE: u64 = 1_700_000_000;

fn left(pid: i32, name: &str, since: u64) -> Left {
    Left { pid, name: name.to_string(), folder: None, since, tail: Vec::new(), stop: StopState::Running }
}

/// The helpers of the agent's own, which began long before the program did.
fn the_helpers() -> Vec<Left> {
    vec![left(700, "node_repl", SINCE - 900), left(701, "context7-mcp", SINCE - 800), left(702, "hindsight", SINCE - 700)]
}

fn the_engine_tells(cx: &mut TestAppContext, workspace: &Entity<Workspace>, events: Vec<Event>) {
    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&THREAD].terminal.clone();
        terminal.update(cx, |terminal, cx| terminal.hears(&events, cx));
    });
    cx.run_until_parked();
}

#[gpui_kit::test]
fn three_helpers_of_the_agent_are_a_line_of_the_tray_and_a_word_in_none_of_the_other_places(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = a_thread_that_runs(cx, the_agent_with_a_build());
    the_engine_tells(cx, &workspace, vec![Event::Running { items: vec![left(PROGRAM, "npm run dev", SINCE)] }, Event::OwnRunning { items: the_helpers() }]);
    crate::workspace::popover_kit::open_chip(cx, handle, "chat-foot-chip-running", "chat-tray-");
    let tray = drawn(cx, handle, "chat-tray-");
    assert!(tray.contains(&"chat-tray-own-line".to_string()), "the helpers are one line of the list: {tray:?}");
    assert_eq!(drawn(cx, handle, "chat-tray-row-").len(), 1, "and no row among the programs of the command: {tray:?}");
    assert_eq!(menu_line(cx, &workspace, THREAD).as_deref(), Some("Processes \u{b7} 1"), "the line of the menu counts the program of the command and no helper");
    cx.update(|cx| workspace.update(cx, |ws, cx| ws.open_pane_proc_popover(THREAD, cx)));
    assert_eq!(drawn(cx, handle, "pane-proc-row-"), [format!("pane-proc-row-{THREAD}-{PROGRAM}")], "the card of the pane has the one row");
    let tab: Vec<u32> = cx.update(|cx| workspace.read(cx).tab_proc_rows(0, &[], cx)).iter().map(|(_, row)| row.pid).collect();
    assert_eq!(tab, [PROGRAM as u32], "and so has the card of the tab");
}

#[gpui_kit::test]
fn helpers_alone_are_no_word_in_any_of_the_four_places(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = a_thread_that_runs(cx, the_agent_with_a_build());
    the_engine_tells(cx, &workspace, vec![Event::OwnRunning { items: the_helpers() }]);
    assert!(drawn(cx, handle, "chat-tray").is_empty() && drawn(cx, handle, "chat-foot-chip-running").is_empty(), "no chip and no list, and so no line in it: {:?}", drawn(cx, handle, "chat-"));
    assert_eq!(menu_line(cx, &workspace, THREAD), None, "no line in the menu");
    let tab = cx.update(|cx| workspace.read(cx).tab_proc_rows(0, &[], cx));
    assert!(tab.is_empty(), "and no row in the card of the tab: {:?}", tab.iter().map(|(_, row)| row.pid).collect::<Vec<_>>());
}
