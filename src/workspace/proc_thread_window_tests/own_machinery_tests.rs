//! The head of a Thread that is at rest says nothing of what its agent keeps for itself (`fix181_agents_by_hand`, t4, b716): the table of trees is
//! `proc_rows_own_tests`; this is the window's word and line, with the processes given.

use super::*;

/// omp at rest with a Python kernel that it keeps for its tools: what the owner saw as `1 running` in the head of an idle Thread.
fn omp_with_a_kernel() -> Vec<ProcStat> {
    let mut procs = the_agent_alone();
    procs.push(proc(310, 300, 90, &["python3", "-m", "ipykernel_launcher", "-f", "/tmp/kernel-1.json"]));
    procs
}

#[gpui_kit::test]
fn the_head_of_a_thread_at_rest_has_no_chip_and_its_menu_no_line(cx: &mut TestAppContext) {
    let (_guard, _handle, workspace) = a_thread_that_runs(cx, omp_with_a_kernel());
    let running = cx.update(|cx| workspace.read(cx).pane_running(THREAD, 600.0, false, cx));
    assert_eq!(running, None, "a Thread whose agent keeps a program of its own and runs nothing for the person says nothing");
    assert_eq!(menu_line(cx, &workspace, THREAD), None, "and its menu has no line of programs");
}

#[cfg(unix)]
#[gpui_kit::test]
fn the_card_of_a_thread_counts_what_a_tool_ran_through_a_shell_and_its_head_says_nothing(cx: &mut TestAppContext) {
    // MENDED to the new fact (build157, item 4): the head of a Thread said `1 running` for the build (`Some(1)`); a Thread's head has no word now,
    // and what is kept is what `Some(1)` stood for: the rows of the card, where the build that the tool ran is the one program and the kernel is not.
    let mut procs = omp_with_a_kernel();
    procs.push(proc(BUILD, 300, 4, &["bash", "-c", "cargo build"]));
    procs.push(proc(BUILD + 1, BUILD, 120, &["cargo", "build"]));
    let (_guard, _handle, workspace) = a_thread_that_runs(cx, procs);
    let (running, rows) = cx.update(|cx| {
        let ws = workspace.read(cx);
        (ws.pane_running(THREAD, 600.0, false, cx), ws.settled_rows(THREAD, false, cx).iter().map(|row| row.pid).collect::<Vec<_>>())
    });
    assert_eq!(running, None, "a Thread's head counts nothing");
    assert_eq!(rows, [BUILD], "the build that the tool ran is the one program, and the kernel is not");
}
