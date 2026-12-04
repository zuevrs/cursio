//! What a pane says of what runs in it, in a window of GPUI's test platform: the word in its head, the line in its menu, and the card that
//! its tab has when it is rested on. The processes are given (nothing is started), and the rows they make are `proc_rows`.

use super::door_tests::quiet_workspace;
use super::panes::{PaneHudPopover, pane_hud_popover};
use super::popover_kit::{click, drawn, window};
use super::proc_card_window_tests::{AGENT, SERVER, SHELL, a_pane_with, told};
use super::proc_rows_tests::{proc, thread_with_a_server};
use super::*;
use crate::project::ProcStat;
use gpui_kit::{AppContext as _, Context, Render, TestAppContext, Window};

/// Cursio's own programs and nothing else under the shell of a Thread: no agent, no program of the person's.
fn only_our_helpers() -> Vec<ProcStat> {
    vec![proc(200, SHELL, 18, &["cursio", "acp", "--name", "omp", "--", "omp"]), proc(400, 200, 15, &["cursio", "mcp"])]
}

#[gpui_kit::test]
fn the_head_says_how_many_rows_run_and_not_how_many_processes(cx: &mut TestAppContext) {
    // Four processes: the agent, the program of the person's, and the two helpers of Cursio that work for the agent.
    let procs = thread_with_a_server();
    assert_eq!(procs.len(), 4);
    let (_guard, handle, workspace, pane) = a_pane_with(cx, procs);
    let shown = drawn(cx, handle, "pane-proc-");
    assert!(shown.contains(&format!("pane-proc-{pane}")), "the head has the word: {shown:?}");
    let running = cx.update(|cx| workspace.read(cx).pane_running(pane, 800.0, false, cx)).expect("something runs");
    // MENDED to the new fact (fix212 item 1): the card lists two rows, the agent's and the server's, and the word counts what is NOT the pane's own
    // agent, so the head says the server only (and holds the server's memory, not the agent's).
    assert_eq!(running.count, 1, "the program: the helpers are no rows, and the agent is the pane");
    // MENDED to the new fact (build157, item 2): what runs in a pane is a process, and the head says `1 process`, not `1 running`.
    assert_eq!(running.words(), "1 process");
    assert_eq!(running.memory, 40 * 1024 * 1024, "the server's memory and not the agent's");
}

#[gpui_kit::test]
fn the_head_says_processes(cx: &mut TestAppContext) {
    // build157, item 2 (the study `research34`): one word for what runs in a pane. The head said `1 running`, which is the word that the Board, the rail
    // and the tab said of an AGENT at its turn; a program in a pane is a process, and the head counts it as one: `1 process`, `2 processes`.
    let mut procs = thread_with_a_server();
    procs.push(proc(202, SHELL, 30, &["node", "worker.js"]));
    let (_guard, handle, workspace, pane) = a_pane_with(cx, procs);
    drawn(cx, handle, "pane-proc-");
    let running = cx.update(|cx| workspace.read(cx).pane_running(pane, 800.0, false, cx)).expect("two programs run");
    assert_eq!((running.count, running.words().as_str()), (2, "2 processes"));
    // One of them ends by itself and is no longer counted.
    let rest: Vec<ProcStat> = {
        let mut procs = thread_with_a_server();
        procs.push(proc(202, SHELL, 30, &["node", "worker.js"]));
        procs.into_iter().filter(|proc| proc.pid != 202).collect()
    };
    super::panes::set_pane_procs_for_test(pane, SHELL, rest);
    let running = cx.update(|cx| workspace.read(cx).pane_running(pane, 800.0, false, cx)).expect("one program runs");
    assert_eq!(running.words(), "1 process");
}

#[gpui_kit::test]
fn the_head_has_no_word_when_nothing_runs_and_our_helpers_alone_are_nothing(cx: &mut TestAppContext) {
    for procs in [Vec::new(), only_our_helpers()] {
        let (_guard, handle, workspace, pane) = a_pane_with(cx, procs);
        let shown = drawn(cx, handle, "pane-proc-");
        assert!(!shown.contains(&format!("pane-proc-{pane}")), "no word: {shown:?}");
        assert_eq!(cx.update(|cx| workspace.read(cx).pane_running(pane, 800.0, false, cx)), None);
        let rows = cx.update(|cx| workspace.read(cx).header_menu_rows(pane, cx));
        assert!(!rows.iter().any(|(_, key, _, _)| key == "processes"), "and no line in the menu: {rows:?}");
    }
}

/// What an agent that has said how it is says: the pane's tile is an agent's (`pane_runs_agent`).
fn said_working() -> crate::wire::PaneStatus {
    crate::wire::PaneStatus {
        state: crate::wire::AgentState::Working,
        message: None,
        serial: 1,
        task: None,
        activity: None,
        agent: Some("omp".to_string()),
        subagents: Vec::new(),
        session: None,
        doing: None,
    }
}

/// The pane's program in front is `program`, and it has said how it is: the pane is an agent's, whatever the program is called.
fn an_agent_in_front(cx: &mut TestAppContext, workspace: &gpui_kit::Entity<Workspace>, pane: PaneId, program: &str) {
    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&pane].terminal.clone();
        terminal.update(cx, |terminal, _| {
            terminal.process = Some(program.to_string());
            terminal.status = Some(said_working());
        });
    });
}

#[gpui_kit::test]
fn an_agent_alone_in_a_terminal_pane_has_no_chip(cx: &mut TestAppContext) {
    // His picture 19: OpenCode alone in a Terminal pane, and the head said `1 running` over the agent itself, in amber because the agent holds
    // more than a gigabyte. The agent is what the pane is: nobody can act on it from the head, and its row (which holds the question) is the
    // card's. Two shapes: an agent that its program's name tells, and one that runs behind another program (omp is `bun cli.ts`, which is a
    // program as far as the rows can tell and the pane's own as far as its tile can).
    let helper = || proc(400, 300, 15, &["cursio", "mcp"]);
    let shapes = [
        ("a known agent", vec![proc(300, SHELL, 1500, &["omp"]), helper()], None),
        ("an agent behind another program", vec![proc(300, SHELL, 1500, &["bun", "cli.ts"]), helper()], Some("cli.ts")),
    ];
    for (what, procs, in_front) in shapes {
        let (_guard, handle, workspace, pane) = a_pane_with(cx, procs);
        if let Some(program) = in_front {
            an_agent_in_front(cx, &workspace, pane, program);
        }
        let shown = drawn(cx, handle, "pane-proc-");
        assert!(!shown.contains(&format!("pane-proc-{pane}")), "{what}: no word in the head: {shown:?}");
        assert_eq!(cx.update(|cx| workspace.read(cx).pane_running(pane, 800.0, false, cx)), None, "{what}");
        let rows = cx.update(|cx| workspace.read(cx).header_menu_rows(pane, cx));
        assert!(!rows.iter().any(|(_, key, _, _)| key == "processes"), "{what}: and no line in the menu: {rows:?}");
        // The card keeps the agent's row, as it always did: the agent's Stop asks first.
        let kept = cx.update(|cx| workspace.read(cx).settled_rows(pane, false, cx));
        assert_eq!(kept.iter().map(|row| row.pid).collect::<Vec<_>>(), [300], "{what}: the agent's row is still the card's");
    }
}

#[gpui_kit::test]
fn the_agents_own_memory_does_not_make_the_chip_heavy(cx: &mut TestAppContext) {
    // The chip is in the colour of a warning when what it counts is heavy: a core kept busy for five seconds, or a gigabyte held. An agent that
    // holds a gigabyte and a half (they do) is not what it counts, so the dev server beside it, which is light, leaves the chip quiet; a server
    // that holds a gigabyte itself is what makes it a warning. The CPU of the same split is `panes::tests` (the shares are told by process).
    for (what, server_mb, heavy) in [("a light server beside a heavy agent", 40, false), ("a server that is itself heavy", 1100, true)] {
        let procs = vec![proc(300, SHELL, 1500, &["omp"]), proc(SERVER, SHELL, server_mb, &["node", "server.js"])];
        let (_guard, _handle, workspace, pane) = a_pane_with(cx, procs);
        let running = cx.update(|cx| workspace.read(cx).pane_running(pane, 800.0, false, cx)).expect("the server runs");
        assert_eq!((running.count, running.heavy), (1, heavy), "{what}: {running:?}");
    }
}

#[gpui_kit::test]
fn the_word_in_the_head_opens_the_card_of_the_pane_and_a_second_press_shuts_it(cx: &mut TestAppContext) {
    let (_guard, handle, _workspace, pane) = a_pane_with(cx, thread_with_a_server());
    assert!(!drawn(cx, handle, "pane-proc-").contains(&format!("pane-proc-popover-{pane}")), "shut at first");
    click(cx, handle, "pane-proc-", &format!("pane-proc-{pane}"));
    assert_eq!(pane_hud_popover(), Some(PaneHudPopover::Processes((None, pane))));
    let shown = drawn(cx, handle, "pane-proc-");
    assert!(shown.contains(&format!("pane-proc-popover-{pane}")), "the card is the one with a row for each program: {shown:?}");
    assert!(shown.contains(&format!("pane-proc-row-{pane}-{AGENT}")) && shown.contains(&format!("pane-proc-row-{pane}-{SERVER}")));
    click(cx, handle, "pane-proc-", &format!("pane-proc-{pane}"));
    assert_eq!(pane_hud_popover(), None);
    assert!(!drawn(cx, handle, "pane-proc-").contains(&format!("pane-proc-popover-{pane}")));
}

#[gpui_kit::test]
fn the_line_of_the_menu_says_the_same_number_as_the_head(cx: &mut TestAppContext) {
    let (_guard, handle, workspace, pane) = a_pane_with(cx, thread_with_a_server());
    drawn(cx, handle, "pane-proc-");
    let rows = cx.update(|cx| workspace.read(cx).header_menu_rows(pane, cx));
    let line = rows.iter().find(|(_, key, _, _)| key == "processes").unwrap_or_else(|| panic!("no Processes line: {rows:?}"));
    // MENDED to the new fact (fix212 item 1): the head's number leaves the pane's own agent out, and the line says the same number.
    // MENDED to the new fact (build157, item 2): the number is said as the head says it now, `1 process`.
    // MENDED again (build157, item 3): the line is `Processes`, a dot and the bare number: the name of the line says what is counted.
    assert_eq!(line.0, "Processes \u{b7} 1");
}

#[gpui_kit::test]
fn a_program_that_ended_says_done_in_the_card_and_is_not_counted_in_the_head(cx: &mut TestAppContext) {
    let (_guard, handle, workspace, pane) = a_pane_with(cx, thread_with_a_server());
    drawn(cx, handle, "pane-proc-");
    // MENDED to the new fact (fix212 item 1): the word counts the server only; the agent is the pane's own and is the card's.
    assert_eq!(cx.update(|cx| workspace.read(cx).pane_running(pane, 800.0, false, cx)).map(|running| running.count), Some(1));
    // The server ends by itself.
    super::panes::set_pane_procs_for_test(pane, SHELL, thread_with_a_server().into_iter().filter(|proc| proc.pid != SERVER).collect());
    let count = cx.update(|cx| {
        let ws = workspace.read(cx);
        let said_done = ws.settled_rows(pane, false, cx).iter().any(|row| row.pid == SERVER && !row.runs());
        (said_done, ws.pane_running(pane, 800.0, false, cx).map(|running| running.count))
    });
    assert_eq!(count, (true, None), "a row that says Done is in the card and not in the word, and the agent alone is no word");
}

/// What the card of a tab is drawn in: a window of its own, as the sidebar and the strip float it.
pub(super) struct Floating(gpui_kit::AnyView);

impl Render for Floating {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl gpui_kit::IntoElement {
        self.0.clone()
    }
}

/// The card of the tab at 0 of a window whose one pane runs `procs`, drawn in a window of its own.
pub(super) fn the_card_of_the_tab(
    cx: &mut TestAppContext,
    workspace: &gpui_kit::Entity<Workspace>,
) -> (gpui_kit::AnyWindowHandle, gpui_kit::Entity<Floating>) {
    let make = cx
        .update(|cx| workspace.update(cx, |ws, cx| ws.facts_card(0, "one".to_string(), None, cx)))
        .expect("a tab that runs something has a card");
    cx.update(|cx| {
        let (handle, view) = gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |window, cx| {
            let card = make(window, cx);
            cx.new(|_| Floating(card))
        })
        .expect("a window");
        (handle, view)
    })
}

#[gpui_kit::test]
fn the_card_of_a_tab_lists_what_runs_in_it_in_the_same_rows_and_has_no_stop(cx: &mut TestAppContext) {
    let (_guard, handle, workspace, _pane) = a_pane_with(cx, thread_with_a_server());
    // A frame of the window first: the card is asked how the tab stands, which needs the layout.
    drawn(cx, handle, "pane-proc-");
    let (card, _view) = the_card_of_the_tab(cx, &workspace);
    let shown = drawn(cx, card, "tab-card-proc");
    assert!(shown.contains(&"tab-card-procs-0".to_string()), "the list: {shown:?}");
    assert_eq!(shown.iter().filter(|name| name.starts_with("tab-card-proc-0-")).count(), 2, "a row for the agent and one for the program: {shown:?}");
    // Read only: not a Stop among them, nor a Stop anyway, nor a question.
    let names = drawn(cx, card, "pane-proc-");
    assert!(names.is_empty(), "the card of a tab does not stop anything: {names:?}");
    assert!(told().is_empty());
}

#[gpui_kit::test]
fn a_press_on_a_row_of_the_card_of_a_tab_opens_the_card_of_its_pane(cx: &mut TestAppContext) {
    let (_guard, handle, workspace, pane) = a_pane_with(cx, thread_with_a_server());
    drawn(cx, handle, "pane-proc-");
    let (card, _view) = the_card_of_the_tab(cx, &workspace);
    drawn(cx, card, "tab-card-proc");
    assert_eq!(pane_hud_popover(), None);
    click(cx, card, "tab-card-proc", "tab-card-proc-0-1");
    assert_eq!(pane_hud_popover(), Some(PaneHudPopover::Processes((None, pane))), "the card of the pane that the row is of is open");
    assert!(told().is_empty(), "and nothing was stopped by it");
}

#[gpui_kit::test]
fn an_agent_whose_pane_the_card_lists_already_is_not_said_twice(cx: &mut TestAppContext) {
    let (_guard, _handle, workspace, pane) = a_pane_with(cx, thread_with_a_server());
    let all = cx.update(|cx| workspace.read(cx).tab_proc_rows(0, &[], cx));
    assert_eq!(all.iter().map(|(_, row)| row.pid).collect::<Vec<_>>(), [AGENT, SERVER]);
    let listed = cx.update(|cx| workspace.read(cx).tab_proc_rows(0, &[pane], cx));
    assert_eq!(listed.iter().map(|(_, row)| row.pid).collect::<Vec<_>>(), [SERVER], "its pane has a line already; the program of the person's has none");
}

#[gpui_kit::test]
fn a_pane_of_another_computer_keeps_no_pid_for_what_runs_in_it_is_looked_for_under_a_process_of_this_mac(cx: &mut TestAppContext) {
    // b979: the window reads what runs in a pane by the pid of its shell, which is a process HERE only for a pane of this Mac. `cached_pane_procs` and
    // `programs_of` already refuse a number from another computer, and a Computer's head draws no word at all (`pane_running`); `attach_pane` noted the
    // pid that a far server told for the panes it had at the connect all the same, and the sample of the tab's card (`tab_proc_rows`), the asleep
    // watch and Stop then looked under whatever process of this Mac has that number. A pane of this Mac keeps its pid; a pane that is not here has none.
    const HERE: PaneId = 66;
    const FAR: PaneId = 67;
    let (_guard, _handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.attach_pane(&crate::wire::PaneInfo { pid: 4242, ..crate::testkit::wire::pane_info_for_test(HERE) }, window, cx);
        ws.machine = Some("devbox".to_string());
        ws.attach_pane(&crate::wire::PaneInfo { pid: 5151, ..crate::testkit::wire::pane_info_for_test(FAR) }, window, cx);
        ws
    });
    assert_eq!(super::panes::pane_shell_pid(&(None, HERE)), 4242, "a pane of this Mac has its shell's pid");
    assert_eq!(super::panes::pane_shell_pid(&(Some("devbox".to_string()), FAR)), 0, "a pane of another computer has none: its pid is a process there");
    // Asked afresh, what the window finds under it is nothing, and so Stop has no pid to send a signal to.
    assert!(cx.update(|cx| workspace.read(cx).settled_rows(FAR, true, cx)).is_empty());
    super::panes::forget_pane_hud(&(None, HERE));
    super::panes::forget_pane_hud(&(Some("devbox".to_string()), FAR));
}
