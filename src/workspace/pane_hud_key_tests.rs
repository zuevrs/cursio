//! The hud of a pane (`panes::PANE_HUD`: what runs in it, its services, the card of its head that is open) belongs to the pane of ONE computer (b993). The server of each
//! computer counts its own panes from 1, so this Mac's pane 7 and devbox's pane 7 are two panes, and what the hud keeps for one must never be what a window draws for the
//! other. A window of GPUI's test platform whose workspace says it is on devbox; this Mac's side is set as this Mac's own window sets it, through the hud's own functions.

use super::door_tests::{quiet_workspace, tab_of};
use super::panes::{PaneHudPopover, pane_hud_popover, set_pane_hud_popover, set_pane_procs_for_test, set_pane_procs_of_for_test};
use super::popover_kit::{drawn, window};
use super::proc_card_window_tests::SHELL;
use super::proc_rows::RowState;
use super::proc_rows_tests::thread_with_a_server;
use super::*;
use gpui_kit::TestAppContext;

/// The number that this Mac's pane and devbox's pane both have. A number that no other test gives a pane.
const PANE: PaneId = 7261;

#[gpui_kit::test]
fn the_card_that_is_open_on_this_macs_pane_is_not_drawn_on_a_computers_pane_of_the_same_number(cx: &mut TestAppContext) {
    let (_guard, handle, _devbox) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.machine = Some("devbox".to_string());
        tab_of(&mut ws, &[PANE], "far", window, cx);
        ws
    });
    // This Mac's pane `PANE` runs a build and its card is open: what this Mac's own window leaves in the hud.
    set_pane_procs_for_test(PANE, SHELL, thread_with_a_server());
    set_pane_hud_popover(Some(PaneHudPopover::Processes((None, PANE))));
    // The window of devbox is drawn, and it has a pane `PANE` of its own: the card is this Mac's, with this Mac's programs in it.
    let heads = drawn(cx, handle, "pane-head-");
    assert!(heads.contains(&format!("pane-head-{PANE}")), "devbox's pane {PANE} is drawn: {heads:?}");
    let cards = drawn(cx, handle, "pane-proc-popover-");
    assert!(cards.is_empty(), "devbox's pane {PANE} draws no card of this Mac's pane {PANE}: {cards:?}");
    assert_eq!(pane_hud_popover(), Some(PaneHudPopover::Processes((None, PANE))), "and drawing devbox's pane does not shut the card of this Mac's pane");
    // The card that is open on devbox's own pane is drawn on it, from what devbox's pane has (and not from this Mac's pane's programs).
    let devbox = (Some("devbox".to_string()), PANE);
    set_pane_procs_of_for_test(devbox.clone(), 0, thread_with_a_server());
    set_pane_hud_popover(Some(PaneHudPopover::Processes(devbox)));
    let cards = drawn(cx, handle, "pane-proc-popover-");
    assert_eq!(cards, vec![format!("pane-proc-popover-{PANE}")], "the card of devbox's own pane is drawn on it");
}

/// b1003: what the card of a pane remembers between frames (`proc_card::ROSTERS`, which rows ended a moment ago, and `ASKING`, the row that asks "Stop omp?") is kept under the same
/// key as the hud, because the windows of every computer share the thread. It was kept by the number alone: devbox's pane `PANE`, which runs nothing, settled its rows against what
/// THIS Mac's pane `PANE` had left, and showed this Mac's agent and server as Done for as long as `DONE_FOR`, and took this Mac's roster's memory of them away. The window is
/// this Mac's, then devbox's (its `machine` is what a window of devbox says), then this Mac's again, as a person goes from one computer to the other.
#[gpui_kit::test]
fn what_the_card_remembers_of_a_pane_is_the_pane_of_one_computer_and_not_the_one_that_has_its_number(cx: &mut TestAppContext) {
    let (_guard, _handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[PANE], "mine", window, cx);
        ws
    });
    set_pane_procs_for_test(PANE, SHELL, thread_with_a_server());
    let rows = |cx: &mut TestAppContext| -> Vec<(u32, RowState)> {
        cx.update(|cx| workspace.read(cx).settled_rows(PANE, false, cx).into_iter().map(|row| (row.pid, row.state)).collect())
    };
    let mine = rows(cx);
    assert_eq!(mine.len(), 2, "this Mac's pane {PANE} has an agent and a server: {mine:?}");
    assert!(mine.iter().all(|(_, state)| *state == RowState::Running), "both run: {mine:?}");
    // The window is devbox's now: its pane `PANE` runs nothing, and says nothing of this Mac's two programs, which are not its to say ended.
    cx.update(|cx| workspace.update(cx, |ws, _| ws.machine = Some("devbox".to_string())));
    set_pane_procs_of_for_test((Some("devbox".to_string()), PANE), 0, Vec::new());
    assert_eq!(rows(cx), Vec::new(), "devbox's pane {PANE} runs nothing: the card has no row, and no Done for the programs of this Mac's pane {PANE}");
    // And back: this Mac's pane has its rows as they were, not as the other computer's look left them.
    cx.update(|cx| workspace.update(cx, |ws, _| ws.machine = None));
    assert_eq!(rows(cx), mine, "this Mac's pane {PANE} is as it was");
}
