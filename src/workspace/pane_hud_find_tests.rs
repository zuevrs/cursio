//! The card that the head of a pane opens (its programs, its services, its helpers) hangs at the body's top right, and so does the bar of the pane's own find. With both up the card stands
//! under the bar and lies over none of it, as the selection's pill does (`panes::selection_pill_top`).

use super::door_tests::{quiet_workspace, tab_of};
use super::panes::{PaneHudPopover, hud_holder, set_pane_hud_popover, set_pane_procs_for_test};
use super::popover_kit::{arrived, spots, window};
use super::proc_card_window_tests::SHELL;
use super::proc_rows_tests::thread_with_a_server;
use super::*;
use crate::design;
use gpui_kit::TestAppContext;

/// A number that no other test gives a pane.
const PANE: PaneId = 7391;

/// Whether two boxes (`[x, y, w, h]`) share any area.
fn meet(a: [f32; 4], b: [f32; 4]) -> bool {
    a[0] < b[0] + b[2] && b[0] < a[0] + a[2] && a[1] < b[1] + b[3] && b[1] < a[1] + a[3]
}

#[test]
fn a_card_of_a_head_hangs_under_the_bar_of_the_find_and_where_there_is_none_under_the_band_alone() {
    let room = Rect::new(design::MD, 0.0, 400.0, 600.0);
    for band in [0.0, 44.0] {
        let free = crate::layers::hang_under(hud_holder(416.0, band, false), room, 320.0, design::XS);
        let under = crate::layers::hang_under(hud_holder(416.0, band, true), room, 320.0, design::XS);
        assert_eq!(free.y, band + design::XS, "no bar: the card hangs a gap under the band, as it always did");
        assert!(under.y >= band + crate::findbar::HEIGHT, "a bar is up: the card hangs under its foot ({} under a band of {band}), not over it", under.y);
        assert!(under.y + under.h <= room.bottom() + 0.01, "and still inside the body: its rows scroll in what is left");
    }
}

#[gpui_kit::test]
fn the_card_of_the_programs_stands_under_the_bar_of_the_find_and_covers_none_of_its_switches(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[PANE], "one", window, cx);
        ws
    });
    set_pane_procs_for_test(PANE, SHELL, thread_with_a_server());
    set_pane_hud_popover(Some(PaneHudPopover::Processes((None, PANE))));
    arrived(cx, handle, "pane-proc-popover-");
    let card = format!("pane-proc-popover-{PANE}");
    let alone = spots(cx, handle, "pane-proc-popover-")[&card];
    // The bar of the find, opened as the key opens it, while the card is open.
    cx.update_window(handle, |_, window, cx| {
        let view = workspace.read(cx).panes[&PANE].view.clone();
        view.update(cx, |view, cx| view.open_find("", window, cx));
    })
    .expect("the window is open");
    arrived(cx, handle, "pane-proc-popover-");
    let all = spots(cx, handle, "");
    let (now, switches) = (all[&card], ["find-case", "find-word", "find-regex"].map(|name| (name, all.get(name).copied())));
    for (name, spot) in switches {
        let spot = spot.unwrap_or_else(|| panic!("{name} is not drawn; what is: {:?}", all.keys().collect::<Vec<_>>()));
        assert!(!meet(now, spot), "the card {now:?} lies over {name} {spot:?}");
    }
    assert!(now[1] > alone[1], "the card went down to stand under the bar: {now:?} where it was {alone:?}");
    set_pane_hud_popover(None);
}
