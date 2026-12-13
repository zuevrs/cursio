//! The card of a row of the list lies over the card docked over a Thread's field (b4648, the pack `pack_heads_cards_and_overlays_1201`): the process card was drawn over the last line of the
//! session card, because the cards docked over the field are laid in the window's deferred layer (`foot_card`) and the card of a row was laid in the tree's own order, which is before every
//! deferred layer. The test reads the ORDER that the window paints in (`probe::painted_over`) and never a point: where the cards stand is not what was wrong. The windows are GPUI's test platform.

use super::beside_card_tests::{card_up, rest_on};
use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::window;
use super::proc_card_window_tests::SHELL;
use super::proc_thread_window_tests::{THREAD, the_agent_with_a_build, the_build_left};
use super::tab_menu_card_tests::render_frame;
use super::*;
use crate::config::TabsLayout;
use crate::probe;
use gpui_kit::TestAppContext;
use std::time::Duration;

#[gpui_kit::test]
fn the_card_of_a_row_is_painted_over_the_process_card_docked_over_the_threads_field(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.config.tabs = TabsLayout::Vertical;
        ws.config.tabs_side = TabsSide::Left;
        tab_of(&mut ws, &[THREAD], "thread", window, cx);
        super::panes::set_pane_procs_for_test(THREAD, SHELL, Vec::new());
        ws
    });
    // The pane shows a Thread whose agent left a build running: the list that the chip opens over its field lists it (the same fixture as `proc_thread_window_tests`).
    let terminal = cx.update(|cx| workspace.read(cx).panes[&THREAD].terminal.clone());
    cx.update(|cx| {
        let hello = crate::chat::Event::Hello { who: "omp".into(), cwd: format!("/w/{THREAD}"), ready: true, session: Some(format!("beside-over-dock-test-{THREAD}")) };
        terminal.update(cx, |terminal, cx| terminal.hears(&[crate::chat::Event::Reset, hello], cx));
    });
    cx.run_until_parked();
    super::panes::set_pane_procs_for_test(THREAD, SHELL, the_agent_with_a_build());
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.hears(&[crate::chat::Event::Running { items: vec![the_build_left()] }], cx)));
    cx.run_until_parked();
    render_frame(handle, cx);
    crate::widgets::advance_clock(Duration::from_millis(600));
    render_frame(handle, cx);
    super::popover_kit::open_chip(cx, handle, "chat-foot-chip-running", "chat-tray");
    rest_on(cx, handle, "side-tab-0", 600);
    assert!(card_up("tab-card-0"), "the pointer has rested on the row: its card is up");
    // The order of one frame is what is asked, so the count of it starts just before that frame.
    probe::start_counting_places();
    render_frame(handle, cx);
    assert!(probe::drawn_of("chat-foot-card").is_some(), "and the list of what runs is drawn over the Thread's field");
    assert_eq!(probe::painted_over("tab-card-0", "chat-foot-card"), Some(true), "the card of the row is painted after the list, so it lies over it and does not lose its last line to it");
}
