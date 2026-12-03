//! A card of a pane's head opens at the size it keeps (his A1223a, «при клике на эту кнопку море - сначала открывается на доли секунд маленькая форма, а потом большая»; the rule of the zone:
//! nothing drawn in the first frame of a card changes its size in the next unless the person did it). `probe::first_size` is what a card measured in the first frame that drew it, and
//! each test here opens one card and watches every frame that draws it while the clock goes on for seconds: the size is what the first frame said. The cards are the pane's, the card of
//! its programs, the card of a tab in the list, the menu of the `...` and the list that `Move to...` opens in its place; the activity list and the door of a hand-off are in
//! `sidebar_activity_tests` and `handoff_door`. The windows are GPUI's test platform with stand-in panes; the processes are given, nothing is started.

use super::agent_window_move_tests::three_tabs;
use super::door_tests::{quiet_workspace, tab_of};
use super::menus::LineDo;
use super::pane_card_tests::{pass, point_to, two_panes};
use super::popover_kit::{click, spots, window};
use super::proc_card_window_tests::a_pane_with;
use super::proc_rows_tests::thread_with_a_server;
use super::tab_menu_card_tests::{center_of, move_to, render_frame};
use super::*;
use crate::config::TabsLayout;
use crate::probe;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::time::Duration;

/// The second pane of `pane_card_tests::two_panes`.
const SECOND: PaneId = 62;

/// Two sizes that are one: the probe writes whole points, and half a point is the rounding.
fn same(a: (f32, f32), b: (f32, f32)) -> bool {
    (a.0 - b.0).abs() <= 0.5 && (a.1 - b.1).abs() <= 0.5
}

/// A frame of the window as a script draws it: a name that the frame does not paint is gone when it ends (`probe::end_frame`), so that a card which was put away is not read as drawn
/// and one that comes back is a first frame again.
fn frame(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    let number = handle.window_id().as_u64();
    cx.update_window(handle, |_, window, cx| {
        probe::begin_frame(number);
        window.render_frame(cx);
        probe::end_frame();
    })
    .expect("the window is open");
}

/// The clock goes on for `millis` in steps of a tenth of a second, a frame is drawn at each, and in every frame that draws the card `name` its size is what its first frame had. How
/// many of the frames drew it, so that a card that was never drawn is not taken for one that kept its size.
fn watch(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str, millis: u64) -> usize {
    let mut seen = 0;
    for _ in 0..(millis / 100) {
        pass(cx, Duration::from_millis(100));
        frame(cx, handle);
        if let Some((_, _, w, h, ..)) = probe::drawn_of(name) {
            let first = probe::first_size(name).unwrap_or_else(|| panic!("{name} is drawn and has no first frame"));
            assert!(same(first, (w, h)), "{name} opened at {first:?} and is {:?} now", (w, h));
            seen += 1;
        }
    }
    seen
}

#[gpui_kit::test]
fn the_card_of_a_pane_opens_at_the_size_it_keeps(cx: &mut TestAppContext) {
    let (_guard, handle, _workspace) = two_panes(cx);
    let heads = spots(cx, handle, "pane-head-");
    let head = heads.get(&format!("pane-head-{SECOND}")).copied().expect("the head of the second pane is drawn");
    probe::forget_exact("tab-card-0");
    point_to(cx, handle, (head[0] + head[2] * 0.55, head[1] + head[3] / 2.0));
    let seen = watch(cx, handle, "tab-card-0", 3000);
    assert!(seen >= 3, "the card was drawn in {seen} frames: too few to say that it keeps its size");
}

#[gpui_kit::test]
fn the_menu_of_the_more_button_opens_at_the_size_it_keeps(cx: &mut TestAppContext) {
    let (_guard, handle, _workspace) = two_panes(cx);
    let heads = spots(cx, handle, "pane-head-");
    let head = heads.get(&format!("pane-head-{SECOND}")).copied().expect("the head of the second pane is drawn");
    // The pointer is on the head first, as it is when the button is pressed: the buttons of a head are lit by it.
    point_to(cx, handle, (head[0] + head[2] * 0.55, head[1] + head[3] / 2.0));
    probe::forget_exact("pane-menu");
    click(cx, handle, "pane-move-", &format!("pane-move-{SECOND}"));
    let seen = watch(cx, handle, "pane-menu", 1500);
    assert!(seen >= 3, "the menu was drawn in {seen} frames: too few to say that it keeps its size");
}

#[gpui_kit::test]
fn the_list_that_move_to_opens_in_the_place_of_the_menu_opens_at_the_size_it_keeps(cx: &mut TestAppContext) {
    let (_guard, handle, first) = three_tabs(cx);
    let at = gpui_kit::point(gpui_kit::px(160.0), gpui_kit::px(120.0));
    let _ = handle.update(cx, |_, window, cx| first.update(cx, |ws, cx| ws.open_head_menu(2, at, window, cx)));
    render_frame(handle, cx);
    assert!(!spots(cx, handle, "pane-menu").is_empty(), "the menu of the pane is drawn");
    probe::forget_exact("pane-menu");
    let _ = handle.update(cx, |_, window, cx| first.update(cx, |ws, cx| ws.line_do(LineDo::Tabs, 2, at, window, cx)));
    let seen = watch(cx, handle, "pane-menu", 1500);
    assert!(seen >= 3, "the list was drawn in {seen} frames: too few to say that it keeps its size");
}

#[gpui_kit::test]
fn the_card_of_the_programs_of_a_pane_opens_at_the_size_it_keeps(cx: &mut TestAppContext) {
    let (_guard, handle, workspace, pane) = a_pane_with(cx, thread_with_a_server());
    let name = format!("pane-proc-popover-{pane}");
    probe::forget_exact(&name);
    cx.update(|cx| workspace.update(cx, |ws, cx| ws.toggle_pane_proc_popover(pane, cx)));
    let seen = watch(cx, handle, &name, 2000);
    assert!(seen >= 3, "the card of the programs was drawn in {seen} frames: too few to say that it keeps its size");
}

#[gpui_kit::test]
fn the_card_of_a_tab_in_the_list_opens_at_the_size_it_keeps(cx: &mut TestAppContext) {
    let (_guard, handle, _workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.config.tabs = TabsLayout::Vertical;
        for (id, name) in [(11, "alpha-tab"), (12, "beta-tab"), (13, "gamma-tab")] {
            tab_of(&mut ws, &[id], name, window, cx);
            ws.panes[&id].terminal.update(cx, |terminal, _| {
                terminal.process = Some("claude".to_string());
                terminal.ports = vec![3000];
            });
        }
        ws
    });
    render_frame(handle, cx);
    crate::widgets::advance_clock(Duration::from_millis(600));
    render_frame(handle, cx);
    probe::forget_exact("tab-card-1");
    move_to(handle, center_of("side-tab-1"), cx);
    let seen = watch(cx, handle, "tab-card-1", 3000);
    assert!(seen >= 3, "the card was drawn in {seen} frames: too few to say that it keeps its size");
}

/// A head says one thing at a time (his A1223a: the small form and then the big one): while the pointer is on a button of the head the card of the head does not come, the button says its
/// own tip, and the card comes only when the pointer is on the free part of the head. The same after the button was pressed and its menu put away, with the hand a little unsteady.
#[gpui_kit::test]
fn the_card_of_the_head_does_not_come_over_a_button_the_pointer_is_on(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = two_panes(cx);
    let more = spots(cx, handle, "pane-move-").get(&format!("pane-move-{SECOND}")).copied().expect("the ... button of the second pane is drawn");
    let (x, y) = (more[0] + more[2] / 2.0, more[1] + more[3] / 2.0);
    probe::forget_exact("tab-card-0");
    point_to(cx, handle, (x, y));
    assert_eq!(watch(cx, handle, "tab-card-0", 3000), 0, "the card of the head came over its own button, which has a tip of its own");
    // The button is pressed, the menu comes and is put away, and the pointer stays on the button, moving a point or two as a hand does.
    click(cx, handle, "pane-move-", &format!("pane-move-{SECOND}"));
    let _ = handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.close_pane_menu(window, cx)));
    point_to(cx, handle, (x + 2.0, y + 1.0));
    point_to(cx, handle, (x + 4.0, y));
    probe::forget_exact("tab-card-0");
    assert_eq!(watch(cx, handle, "tab-card-0", 3000), 0, "the card of the head came over the button after its menu was put away");
}

/// And the way back: the card comes on the free part of the head, goes as the pointer reaches a button, and comes again when the pointer is back on the free part (a hand moves a little, and
/// the card is asked for by the move that is heard after the head offers it again).
#[gpui_kit::test]
fn the_card_of_the_head_goes_while_the_pointer_is_on_a_button_and_comes_when_it_is_off_it(cx: &mut TestAppContext) {
    let (_guard, handle, _workspace) = two_panes(cx);
    let heads = spots(cx, handle, "pane-head-");
    let head = heads.get(&format!("pane-head-{SECOND}")).copied().expect("the head of the second pane is drawn");
    let more = spots(cx, handle, "pane-move-").get(&format!("pane-move-{SECOND}")).copied().expect("the ... button of the second pane is drawn");
    let (free, button) = ((head[0] + head[2] * 0.55, head[1] + head[3] / 2.0), (more[0] + more[2] / 2.0, more[1] + more[3] / 2.0));
    probe::forget_exact("tab-card-0");
    point_to(cx, handle, free);
    assert!(watch(cx, handle, "tab-card-0", 1500) >= 3, "the card comes on the free part of the head");
    point_to(cx, handle, button);
    assert_eq!(watch(cx, handle, "tab-card-0", 1500), 0, "and it is gone while the pointer is on a button, which says its own tip");
    point_to(cx, handle, free);
    point_to(cx, handle, (free.0 + 2.0, free.1));
    assert!(watch(cx, handle, "tab-card-0", 1500) >= 3, "and it comes again when the pointer is back on the free part");
}
