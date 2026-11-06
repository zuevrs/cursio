//! What a Thread's pane says of what runs in it, in a window of GPUI's test platform. The agent of a Thread is the pane itself, and the Thread
//! has the agent's Stop, so the agent is no row of the pane's programs, in the card and in the card of the tab alike; what the agent started is
//! a row with a Stop, as in any pane. The head of a Thread has no word for them and its menu no line (the chip at its foot counts them,
//! `build157`, item 4). The processes are given (nothing is started); the one place that says which is a row is `proc_rows::rows_of`, and its
//! table is in `proc_rows_tests`.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::{click, drawn, window};
use super::proc_card_window_tests::{AGENT, SERVER, SHELL, a_pane_with};
use super::proc_rows_tests::{proc, thread_with_a_server};
use super::*;
use crate::project::ProcStat;
use gpui_kit::{AnyWindowHandle, TestAppContext};

/// The pane that shows the Thread.
pub(super) const THREAD: PaneId = 81;
/// A build that the Thread's agent started.
pub(super) const BUILD: u32 = 500;

/// What a Thread's pane runs when nothing but its agent does: Cursio's `acp` that speaks for it, the agent, and the tools it has.
fn the_agent_alone() -> Vec<ProcStat> {
    vec![
        proc(200, SHELL, 18, &["cursio", "acp", "--name", "omp", "--", "omp"]),
        proc(300, 200, 342, &["omp"]),
        proc(400, 300, 15, &["cursio", "mcp"]),
    ]
}

/// The same, and a build that the agent started.
pub(super) fn the_agent_with_a_build() -> Vec<ProcStat> {
    let mut procs = the_agent_alone();
    procs.push(proc(BUILD, 300, 120, &["cargo", "build"]));
    procs
}

/// A window with one tab of one pane that shows a Thread, whose processes are `procs`.
pub(super) fn a_thread_that_runs(cx: &mut TestAppContext, procs: Vec<ProcStat>) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    let (guard, handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[THREAD], "thread", window, cx);
        // Nothing runs until the pane is a Thread, and that is given before any frame is drawn: a frame that came first looked at the machine
        // for the pane's made-up pid (the pane's number plus 100), and a program that lived under that number for a moment, as one does when
        // the numbers come round again, was a row that said Done after the given ones were put in (`Roster::settle`; both tests failed so
        // once in 20 runs of the whole suite). The given ones cannot come first: a pane that is no Thread yet has the agent for a row.
        super::panes::set_pane_procs_for_test(THREAD, SHELL, Vec::new());
        ws
    });
    // What a program that began a conversation would have told: the pane shows a Thread. What a Thread has written is kept under its session
    // and its folder (and by the whole test process), so these are this test's own.
    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&THREAD].terminal.clone();
        let hello = crate::chat::Event::Hello {
            who: "omp".into(),
            cwd: format!("/w/{THREAD}"),
            ready: true,
            session: Some(format!("proc-thread-test-{THREAD}")),
        };
        terminal.update(cx, |terminal, cx| terminal.hears(&[crate::chat::Event::Reset, hello], cx));
    });
    cx.run_until_parked();
    super::panes::set_pane_procs_for_test(THREAD, SHELL, procs);
    assert!(cx.update(|cx| workspace.read(cx).panes[&THREAD].shows_chat()), "the pane shows a Thread");
    (guard, handle, workspace)
}

fn menu_line(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId) -> Option<String> {
    let rows = cx.update(|cx| workspace.read(cx).header_menu_rows(pane, cx));
    rows.into_iter().find(|(_, key, _, _)| key == "processes").map(|(words, _, _, _)| words)
}

/// What the agent's own account of the build it left running looks like when the engine tells it (`chat::Event::Running`): the foot of the
/// Thread counts it, as `Running 1`.
pub(super) fn the_build_left() -> crate::running::Left {
    crate::running::Left {
        pid: BUILD as i32,
        name: "cargo build".into(),
        folder: Some(format!("/w/{THREAD}")),
        since: 1_700_000_000,
        tail: Vec::new(),
        stop: crate::running::StopState::Running,
    }
}

#[gpui_kit::test]
fn a_thread_has_no_head_chip_when_its_foot_has_one(cx: &mut TestAppContext) {
    // build157, Pack 1 item 4: after r190 a Thread said what runs in it twice, in its head (`1 running`, from the window's own sample of the
    // pane's processes) and in its foot (`Running 1`, from what the agent itself told), and the two cards worded one stop two ways. A Thread has
    // the foot's chip only; the head's word and the line of its menu are for a Terminal pane, which has nothing else to say it by.
    let (_guard, handle, workspace) = a_thread_that_runs(cx, the_agent_with_a_build());
    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&THREAD].terminal.clone();
        terminal.update(cx, |terminal, cx| terminal.hears(&[crate::chat::Event::Running { items: vec![the_build_left()] }], cx));
    });
    cx.run_until_parked();
    let left = cx.update(|cx| workspace.read(cx).panes[&THREAD].terminal.read(cx).chat().map_or(0, |log| log.running.len()));
    assert_eq!(left, 1, "the agent told what it left running, so the foot of the Thread has its chip");
    let foot = drawn(cx, handle, "chat-foot-chip-");
    assert!(foot.iter().any(|name| name == "chat-foot-chip-running"), "the foot has the one chip, `Running 1`: {foot:?}");
    let shown = drawn(cx, handle, "pane-proc-");
    assert!(!shown.contains(&format!("pane-proc-{THREAD}")), "the head has no chip beside it: {shown:?}");
    assert_eq!(cx.update(|cx| workspace.read(cx).pane_running(THREAD, 800.0, false, cx)), None, "nothing is counted in the head");
    assert_eq!(menu_line(cx, &workspace, THREAD), None, "and the menu has no line of processes");
}

#[gpui_kit::test]
fn a_thread_that_runs_only_its_agent_has_no_word_no_card_and_no_line_in_its_menu(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = a_thread_that_runs(cx, the_agent_alone());
    let shown = drawn(cx, handle, "pane-proc-");
    assert!(!shown.contains(&format!("pane-proc-{THREAD}")), "no word in the head: {shown:?}");
    assert_eq!(cx.update(|cx| workspace.read(cx).pane_running(THREAD, 800.0, false, cx)), None, "nothing is counted");
    assert_eq!(menu_line(cx, &workspace, THREAD), None, "no line in the menu");
    assert!(cx.update(|cx| workspace.read(cx).settled_rows(THREAD, false, cx)).is_empty(), "and no row for a card to have");
    assert!(cx.update(|cx| workspace.read(cx).tab_proc_rows(0, &[], cx)).is_empty(), "nor for the card of the tab");
}

#[gpui_kit::test]
fn a_thread_whose_agent_runs_a_build_has_the_build_to_stop_in_the_card_that_a_row_of_the_tab_opens(cx: &mut TestAppContext) {
    // MENDED to the new fact (build157, item 4): this test said that the head of a Thread counts the build (`1 running`), has a line of it in the
    // menu and opens the card by its word. A Thread has the foot's chip for that (`a_thread_has_no_head_chip_when_its_foot_has_one`), so the head
    // says nothing and the menu has no line; what is kept is the card, which a press on the build's row in the card of the tab still opens
    // (`open_pane_proc_popover`), with the build and its Stop and not the agent.
    let (_guard, handle, workspace) = a_thread_that_runs(cx, the_agent_with_a_build());
    let shown = drawn(cx, handle, "pane-proc-");
    assert!(!shown.contains(&format!("pane-proc-{THREAD}")), "no word in the head: {shown:?}");
    assert_eq!(cx.update(|cx| workspace.read(cx).pane_running(THREAD, 800.0, false, cx)), None, "nothing is counted in the head");
    assert_eq!(menu_line(cx, &workspace, THREAD), None, "and the menu has no line");
    cx.update(|cx| workspace.update(cx, |ws, cx| ws.open_pane_proc_popover(THREAD, cx)));
    let shown = drawn(cx, handle, "pane-proc-");
    assert!(shown.contains(&format!("pane-proc-popover-{THREAD}")), "the row of the tab opened the card: {shown:?}");
    let rows: Vec<&String> = shown.iter().filter(|name| name.starts_with(&format!("pane-proc-row-{THREAD}-"))).collect();
    assert_eq!(rows, [&format!("pane-proc-row-{THREAD}-{BUILD}")], "one row, the build's: {shown:?}");
    assert!(shown.contains(&format!("pane-proc-stop-{THREAD}-{BUILD}")), "with a Stop: {shown:?}");
    assert!(!shown.iter().any(|name| name.ends_with("-300")), "no row, no Stop for the agent, whose Stop is the Thread's: {shown:?}");
}

#[gpui_kit::test]
fn the_card_and_the_card_of_the_tab_agree_in_a_thread_and_the_head_says_nothing(cx: &mut TestAppContext) {
    // MENDED to the new fact (build157, item 4): the word of the head and the line of the menu were two more places that agreed with the card
    // and the card of the tab (`Some(1)` and a line that ended `1 running`); a Thread has neither, and the other two still list the build.
    let (_guard, handle, workspace) = a_thread_that_runs(cx, the_agent_with_a_build());
    drawn(cx, handle, "pane-proc-");
    let (card, word, tab, line) = cx.update(|cx| {
        let ws = workspace.read(cx);
        (
            ws.settled_rows(THREAD, false, cx).iter().map(|row| row.pid).collect::<Vec<_>>(),
            ws.pane_running(THREAD, 800.0, false, cx).map(|running| running.count),
            ws.tab_proc_rows(0, &[], cx).iter().map(|(_, row)| row.pid).collect::<Vec<_>>(),
            ws.header_menu_rows(THREAD, cx).iter().any(|(_, key, _, _)| key == "processes"),
        )
    });
    assert_eq!(card, [BUILD], "the card");
    assert_eq!(word, None, "no word in the head");
    assert_eq!(tab, [BUILD], "the card of the tab");
    assert!(!line, "no line in the menu");
}

#[gpui_kit::test]
fn the_same_agent_on_a_terminal_screen_keeps_its_row_and_its_question(cx: &mut TestAppContext) {
    // The pane of `a_pane_with` is a Terminal's: the agent is a program that the shell started, and its row is the one that asks before it stops.
    let (_guard, handle, workspace, pane) = a_pane_with(cx, thread_with_a_server());
    click(cx, handle, "pane-proc-", &format!("pane-proc-{pane}"));
    let shown = drawn(cx, handle, "pane-proc-");
    assert!(shown.contains(&format!("pane-proc-row-{pane}-{AGENT}")), "the agent has its row: {shown:?}");
    assert!(shown.contains(&format!("pane-proc-row-{pane}-{SERVER}")), "and the server has its own: {shown:?}");
    // MENDED to the new fact (fix212 item 1): the card keeps both rows, and the head counts the server only (the agent is the pane's own).
    assert_eq!(cx.update(|cx| workspace.read(cx).pane_running(pane, 800.0, false, cx)).map(|running| running.count), Some(1));
    click(cx, handle, "pane-proc-", &format!("pane-proc-stop-{pane}-{AGENT}"));
    let asked = drawn(cx, handle, "pane-proc-");
    assert!(asked.contains(&format!("pane-proc-confirm-{pane}-{AGENT}")), "its Stop asks first: {asked:?}");
}

/// What a Thread's agent keeps for itself is no running program of the person's (`fix181_agents_by_hand`, t4).
mod own_machinery_tests;
