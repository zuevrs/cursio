//! The head of a Thread whose agent runs through an adapter (`fix176_thread_across_agents`, t5), in a window of GPUI's test platform: an idle Thread has
//! no word, no line in its menu and no row to stop, however its adapter's processes are called, and a build that the agent started through a shell
//! is the one row that its card has (the head of a Thread has no word for it since `build157`, item 4: the chip at its foot counts it). The table of
//! trees is `proc_rows_agent_tests`; the processes are given (nothing is started).

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::{drawn, window};
use super::proc_card_window_tests::SHELL;
use super::proc_rows_tests::proc;
use super::*;
use crate::project::ProcStat;
use gpui_kit::{AnyWindowHandle, TestAppContext};

/// The pane that shows the Thread.
const THREAD: PaneId = 82;

/// What a Thread of Claude Code runs when it does nothing: Cursio's `acp` that speaks for it, the adapter, the agent's program below the adapter and
/// the tools it has.
fn claude_idle() -> Vec<ProcStat> {
    vec![
        proc(200, SHELL, 18, &["cursio", "acp", "--name", "Claude Code", "--", "claude-agent-acp"]),
        proc(300, 200, 120, &["node", "/Users/me/.cursio/adapters/node_modules/@agentclientprotocol/claude-agent-acp/dist/index.js"]),
        proc(400, 300, 380, &["node", "/Users/me/.cursio/adapters/node_modules/@anthropic-ai/claude-agent-sdk/cli.js"]),
        proc(500, 400, 15, &["cursio", "mcp"]),
    ]
}

/// The same, and a build that the agent started through its shell.
fn claude_with_a_build() -> Vec<ProcStat> {
    let mut procs = claude_idle();
    procs.push(proc(600, 400, 4, &["bash", "-c", "cargo build --release"]));
    procs.push(proc(601, 600, 120, &["cargo", "build", "--release"]));
    procs
}

/// A window with one tab of one pane that shows a Thread of Claude Code, whose processes are `procs`.
fn a_claude_thread_that_runs(cx: &mut TestAppContext, procs: Vec<ProcStat>) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    let (guard, handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[THREAD], "thread", window, cx);
        // Nothing runs until the pane is a Thread, and that is given before any frame is drawn (see `proc_thread_window_tests`).
        super::panes::set_pane_procs_for_test(THREAD, SHELL, Vec::new());
        ws
    });
    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&THREAD].terminal.clone();
        let hello = crate::chat::Event::Hello {
            who: "Claude Code".into(),
            cwd: format!("/w/{THREAD}"),
            ready: true,
            session: Some(format!("proc-adapter-test-{THREAD}")),
        };
        terminal.update(cx, |terminal, cx| terminal.hears(&[crate::chat::Event::Reset, hello], cx));
    });
    cx.run_until_parked();
    super::panes::set_pane_procs_for_test(THREAD, SHELL, procs);
    assert!(cx.update(|cx| workspace.read(cx).panes[&THREAD].shows_chat()), "the pane shows a Thread");
    (guard, handle, workspace)
}

#[gpui_kit::test]
fn an_idle_thread_of_an_adapter_has_no_word_no_line_and_no_row(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = a_claude_thread_that_runs(cx, claude_idle());
    let shown = drawn(cx, handle, "pane-proc-");
    assert!(!shown.contains(&format!("pane-proc-{THREAD}")), "no word in the head: {shown:?}");
    assert_eq!(cx.update(|cx| workspace.read(cx).pane_running(THREAD, 800.0, false, cx)), None, "nothing is counted");
    let line = cx.update(|cx| workspace.read(cx).header_menu_rows(THREAD, cx).into_iter().find(|(_, key, _, _)| key == "processes"));
    assert!(line.is_none(), "no line in the menu: {line:?}");
    assert!(cx.update(|cx| workspace.read(cx).settled_rows(THREAD, false, cx)).is_empty(), "and no row for a card to have");
    assert!(cx.update(|cx| workspace.read(cx).tab_proc_rows(0, &[], cx)).is_empty(), "nor for the card of the tab");
}

#[gpui_kit::test]
fn a_build_that_the_agent_started_through_a_shell_is_the_one_thing_that_runs(cx: &mut TestAppContext) {
    // MENDED to the new fact (build157, item 4): the head of a Thread said `1 running` for the build; the head of a Thread has no word now (its
    // foot has the chip), and what is kept is that the build, and not the agent that started it, is the one row that a card has.
    let (_guard, handle, workspace) = a_claude_thread_that_runs(cx, claude_with_a_build());
    let shown = drawn(cx, handle, "pane-proc-");
    assert!(!shown.contains(&format!("pane-proc-{THREAD}")), "no word in the head: {shown:?}");
    assert_eq!(cx.update(|cx| workspace.read(cx).pane_running(THREAD, 800.0, false, cx)), None, "the head counts nothing");
    let rows = cx.update(|cx| workspace.read(cx).settled_rows(THREAD, false, cx));
    assert_eq!(rows.iter().map(|row| row.pid).collect::<Vec<_>>(), [600], "the card has the build's shell, which Stop ends with the build");
}
