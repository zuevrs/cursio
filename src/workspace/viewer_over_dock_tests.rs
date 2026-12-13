//! The sheet that shows a picture (`picture_sheet`) is painted over the cards docked over a Thread's field. Those cards are laid after the tree (`foot_card`) and the sheet is a child of the
//! window's own tree, which is before every layer laid after it: the card of what the agent left running lay over the picture that `Expand` of a diagram opens, and took the presses meant for
//! it. While a sheet of the window is up the cards stand in their place, under it (`chat_ui::sheet_over_cards`). The test reads the ORDER that the window paints in (`probe::painted_over`) and
//! never a point: where the cards stand is not what was wrong. The windows are GPUI's test platform.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::window;
use super::proc_card_window_tests::SHELL;
use super::proc_thread_window_tests::{THREAD, the_agent_with_a_build, the_build_left};
use super::tab_menu_card_tests::render_frame;
use super::*;
use crate::chat_ui::ThreadPicture;
use crate::config::TabsLayout;
use crate::probe;
use gpui_kit::TestAppContext;
use std::time::Duration;

#[gpui_kit::test]
fn the_sheet_of_a_picture_is_painted_over_the_process_card_docked_over_the_threads_field(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.config.tabs = TabsLayout::Vertical;
        ws.config.tabs_side = TabsSide::Left;
        tab_of(&mut ws, &[THREAD], "thread", window, cx);
        super::panes::set_pane_procs_for_test(THREAD, SHELL, Vec::new());
        ws
    });
    // The pane shows a Thread whose agent left a build running: the list that the chip of its foot opens over its field lists it (the same fixture as `proc_thread_window_tests`).
    let terminal = cx.update(|cx| workspace.read(cx).panes[&THREAD].terminal.clone());
    cx.update(|cx| {
        let hello = crate::chat::Event::Hello { who: "omp".into(), cwd: format!("/w/{THREAD}"), ready: true, session: Some(format!("viewer-over-dock-test-{THREAD}")) };
        terminal.update(cx, |terminal, cx| terminal.hears(&[crate::chat::Event::Reset, hello], cx));
    });
    cx.run_until_parked();
    super::panes::set_pane_procs_for_test(THREAD, SHELL, the_agent_with_a_build());
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.hears(&[crate::chat::Event::Running { items: vec![the_build_left()] }], cx)));
    cx.run_until_parked();
    render_frame(handle, cx);
    crate::widgets::advance_clock(Duration::from_millis(600));
    render_frame(handle, cx);
    // MENDED to the new fact: the tray that stood over the field by itself is gone, and what the agent left running is a list that the chip `Running 1` opens: a card docked over the field while it is open.
    super::popover_kit::open_chip(cx, handle, "chat-foot-chip-running", "chat-tray");
    probe::start_counting_places();
    render_frame(handle, cx);
    assert!(probe::drawn_of("chat-foot-card").is_some(), "the list of what runs is drawn over the Thread's field");

    // What `Expand` of a diagram does: the sheet of the picture opens over the window (the file is not there: the sheet is up all the same, with its note).
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.open_viewer(ThreadPicture::file(PathBuf::from("/viewer-over-dock-test/none.png"), ""), window, cx))).expect("the window is open");
    cx.run_until_parked();
    probe::start_counting_places();
    render_frame(handle, cx);
    assert!(probe::drawn_of("viewer-backdrop").is_some(), "the sheet of the picture is up");
    assert!(probe::drawn_of("chat-foot-card").is_some(), "and the list is under it, drawn still");
    assert_eq!(probe::painted_over("viewer-backdrop", "chat-foot-card"), Some(true), "the sheet is painted after the list, so it lies over it and the card takes none of its presses");
}
