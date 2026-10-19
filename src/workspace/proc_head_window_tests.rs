//! What a pane says of what runs in it, in a window of GPUI's test platform: the word in its head, the line in its menu, and the card that
//! its tab has when it is rested on. The processes are given (nothing is started), and the rows they make are `proc_rows`.

use super::panes::{PaneHudPopover, pane_hud_popover};
use super::popover_kit::{click, drawn};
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
    assert_eq!(running.count, 2, "the agent and the program: the helpers are no rows");
    assert_eq!(running.words(), "2 running");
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

#[gpui_kit::test]
fn the_word_in_the_head_opens_the_card_of_the_pane_and_a_second_press_shuts_it(cx: &mut TestAppContext) {
    let (_guard, handle, _workspace, pane) = a_pane_with(cx, thread_with_a_server());
    assert!(!drawn(cx, handle, "pane-proc-").contains(&format!("pane-proc-popover-{pane}")), "shut at first");
    click(cx, handle, "pane-proc-", &format!("pane-proc-{pane}"));
    assert_eq!(pane_hud_popover(), Some(PaneHudPopover::Processes(pane)));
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
    assert_eq!(line.0, "Processes \u{b7} 2 running");
}

#[gpui_kit::test]
fn a_program_that_ended_says_done_in_the_card_and_is_not_counted_in_the_head(cx: &mut TestAppContext) {
    let (_guard, handle, workspace, pane) = a_pane_with(cx, thread_with_a_server());
    drawn(cx, handle, "pane-proc-");
    assert_eq!(cx.update(|cx| workspace.read(cx).pane_running(pane, 800.0, false, cx)).map(|running| running.count), Some(2));
    // The server ends by itself.
    super::panes::set_pane_procs_for_test(pane, SHELL, thread_with_a_server().into_iter().filter(|proc| proc.pid != SERVER).collect());
    let count = cx.update(|cx| {
        let ws = workspace.read(cx);
        let said_done = ws.settled_rows(pane, false, cx).iter().any(|row| row.pid == SERVER && !row.runs());
        (said_done, ws.pane_running(pane, 800.0, false, cx).map(|running| running.count))
    });
    assert_eq!(count, (true, Some(1)), "a row that says Done is in the card and not in the word");
}

/// What the card of a tab is drawn in: a window of its own, as the sidebar and the strip float it.
struct Floating(gpui_kit::AnyView);

impl Render for Floating {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl gpui_kit::IntoElement {
        self.0.clone()
    }
}

/// The card of the tab at 0 of a window whose one pane runs `procs`, drawn in a window of its own.
fn the_card_of_the_tab(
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
    // Read only: not a Stop among them, nor a Force quit, nor a question.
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
    assert_eq!(pane_hud_popover(), Some(PaneHudPopover::Processes(pane)), "the card of the pane that the row is of is open");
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
