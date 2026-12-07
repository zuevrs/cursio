//! The card under a Terminal pane that has nothing running in it any more (`pane_ended_card`): which panes have one, and that its one button puts the pane away. The words are not read: only that
//! a pane that is well says nothing, that one that ended well is not told as a failure, and that a lost pane is lost whatever its code was. A window of GPUI's test platform with stand-in panes.

use super::door_tests::{quiet_workspace, tab_of};
use super::pane_ended_card::words;
use super::popover_kit::{click, spots, window};
use super::*;
use gpui_kit::TestAppContext;
use gpui_kit::test::TestWindowExt as _;

// Numbers that no other test gives a pane: what the window knows of a pane is kept for each pane number for the whole run.
const A: PaneId = 9411;
const B: PaneId = 9412;

#[test]
fn a_pane_that_is_well_has_no_card_one_that_ended_is_told_by_how_it_ended_and_a_lost_pane_is_lost_whatever_its_code_was() {
    assert_eq!(words(None, false), None);
    let failed = words(Some(3), false).expect("a program that ended has a card");
    assert!(failed.failed, "a program that ended with a code failed");
    let ended = words(Some(0), false).expect("so has one that ended well");
    assert!(!ended.failed, "a program that ended well is told, and not as a failure");
    assert_ne!(ended.headline, failed.headline, "and is not told as one that failed");
    let lost = words(Some(0), true).expect("a lost pane has one");
    assert!(lost.failed, "a lost pane is a failure whatever its code was");
    assert_ne!(lost.headline, failed.headline, "and says that it is lost, not how its program ended");
    assert_eq!(words(None, true), Some(lost), "a pane that never said a code is lost all the same");
}

#[gpui_kit::test]
fn the_card_is_drawn_for_the_pane_whose_program_ended_and_its_button_puts_that_pane_away(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[A, B], "tab", window, cx);
        ws.active = 0;
        ws
    });
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(1000.0), gpui_kit::px(700.0)));
        window.bounds_changed(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    assert!(spots(cx, handle, "pane-ended-").is_empty(), "no pane has ended: no card");

    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&B].terminal.clone();
        terminal.update(cx, |terminal, _| terminal.exited = Some(3));
        workspace.update(cx, |_, cx| cx.notify());
    });
    let drawn = spots(cx, handle, "pane-ended-");
    assert!(drawn.contains_key(&format!("pane-ended-{B}")), "the pane that ended has its card: {:?}", drawn.keys());
    assert!(drawn.contains_key(&format!("pane-ended-close-{B}")), "with the button that puts it away");
    assert!(!drawn.contains_key(&format!("pane-ended-{A}")), "and the pane beside it, which runs, has none");

    click(cx, handle, "pane-ended-", &format!("pane-ended-close-{B}"));
    cx.update(|cx| assert!(!workspace.read(cx).panes.contains_key(&B), "the button closed the pane that ended"));
    assert!(spots(cx, handle, "pane-ended-").is_empty(), "and its card went with it");
}
