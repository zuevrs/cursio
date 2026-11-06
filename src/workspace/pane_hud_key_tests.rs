//! The hud of a pane (`panes::PANE_HUD`: what runs in it, its services, the card of its head that is open) belongs to the pane of ONE computer (b993). The server of each
//! computer counts its own panes from 1, so this Mac's pane 7 and devbox's pane 7 are two panes, and what the hud keeps for one must never be what a window draws for the
//! other. A window of GPUI's test platform whose workspace says it is on devbox; this Mac's side is set as this Mac's own window sets it, through the hud's own functions.

use super::door_tests::{quiet_workspace, tab_of};
use super::panes::{PaneHudPopover, pane_hud_popover, set_pane_hud_popover, set_pane_procs_for_test, set_pane_procs_of_for_test};
use super::popover_kit::{drawn, window};
use super::proc_card_window_tests::SHELL;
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
