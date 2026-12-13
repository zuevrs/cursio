//! A Stop that the system will not take, on the row of a Terminal pane's program (`proc_card::stop_row`), in a window of GPUI's test platform: the row says that it did not
//! stop and why, offers Try again, and has no Stop that was never sent to press; a second press that the system takes is any other Stop, and the row says Stopping. The
//! stand-in for the system answers as the test says and sends no signal.

use super::popover_kit::{click, drawn};
use super::proc_card::{Reach, set_reach_for_test};
use super::proc_card_window_tests::{SERVER, SHELL, a_pane_with};
use super::proc_rows::RowState;
use super::proc_rows_tests::thread_with_a_server;
use super::*;
use gpui_kit::TestAppContext;
use std::cell::{Cell, RefCell};

thread_local! {
    /// What the system was told to end while it took the Stop, as (the pane's shell, the programs, whether it was a Stop anyway).
    static SENT: RefCell<Vec<(u32, Vec<u32>, bool)>> = const { RefCell::new(Vec::new()) };
    /// Whether the system takes a Stop now; when it does not it refuses with a reason.
    static TAKES: Cell<bool> = const { Cell::new(false) };
}

fn system(shell: u32, pids: &[u32], force: bool) -> Result<(), String> {
    if !TAKES.get() {
        return Err("not allowed".to_string());
    }
    SENT.with(|sent| sent.borrow_mut().push((shell, pids.to_vec(), force)));
    Ok(())
}

fn still_there(_pid: u32) -> bool {
    true
}

fn rows_of(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId) -> Vec<(u32, RowState)> {
    cx.update(|cx| workspace.read(cx).settled_rows(pane, false, cx).into_iter().map(|row| (row.pid, row.state)).collect())
}

#[gpui_kit::test]
fn a_stop_that_the_system_refuses_says_so_on_the_row_and_try_again_tells_the_program_once_more(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, workspace, pane) = a_pane_with(cx, thread_with_a_server());
    SENT.with(|sent| sent.borrow_mut().clear());
    TAKES.set(false);
    set_reach_for_test(Reach { stop: system, alive: still_there });
    cx.update(|cx| workspace.update(cx, |ws, cx| ws.toggle_pane_proc_popover(pane, cx)));

    click(cx, handle, "pane-proc-", &format!("pane-proc-stop-{pane}-{SERVER}"));
    let shown = drawn(cx, handle, "pane-proc-");
    assert!(shown.contains(&format!("pane-proc-retry-{pane}-{SERVER}")), "the row offers to try again: {shown:?}");
    assert!(shown.contains(&format!("pane-proc-state-{pane}-{SERVER}")), "and says that it did not stop, and why: {shown:?}");
    assert!(
        !shown.contains(&format!("pane-proc-stop-{pane}-{SERVER}")) && !shown.contains(&format!("pane-proc-force-{pane}-{SERVER}")),
        "no Stop and no Stop anyway for a program that was never told: {shown:?}"
    );
    assert_eq!(rows_of(cx, &workspace, pane)[1], (SERVER, RowState::DidNotStop));
    assert!(SENT.with(|sent| sent.borrow().is_empty()), "nothing was sent: the system said no");

    // The system takes it this time: the same Stop, once, and the row is Stopping as any other.
    TAKES.set(true);
    click(cx, handle, "pane-proc-", &format!("pane-proc-retry-{pane}-{SERVER}"));
    assert_eq!(SENT.with(|sent| sent.borrow().clone()), [(SHELL, vec![SERVER], false)], "Try again asks again, and does not kill");
    let shown = drawn(cx, handle, "pane-proc-");
    assert!(!shown.contains(&format!("pane-proc-retry-{pane}-{SERVER}")), "the offer is gone with the refusal: {shown:?}");
    assert_eq!(rows_of(cx, &workspace, pane)[1], (SERVER, RowState::Stopping));
}
