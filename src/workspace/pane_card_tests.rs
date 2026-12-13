//! The card of one pane (b3332): the card that a tab has when it is rested on (its mark, how it stands, its folder, what its agent said last, its programs), for a single
//! pane of the tab, opened when the pointer rests on the pane's head. A tab of two panes has the list of its panes for a card, and the card of one of them is that
//! pane's rows alone. The window is GPUI's test platform; the processes are given, nothing is started.

// The card of a head does not come over the bar of the pane's own find.
mod find_open;

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::{drawn, spots, window};
use super::proc_card_window_tests::{SHELL, reach_the_stand_in};
use super::proc_rows_tests::{proc, thread_with_a_server};
use super::*;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, AppContext as _, Context, Render, TestAppContext, Window};
use std::time::Duration;

const FIRST: PaneId = 61;
const SECOND: PaneId = 62;
/// The shell of the second pane (a stand-in's is its number and 100) and the one program that runs in it.
const OTHER_SHELL: u32 = 162;
const WORKER: u32 = 500;

/// One tab of two panes: the first has an agent with a server under its shell (`thread_with_a_server`), the second a worker of its own.
pub(super) fn two_panes(cx: &mut TestAppContext) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    let worker = proc(WORKER, OTHER_SHELL, 30, &["node", "worker.js"]);
    let mut procs = thread_with_a_server();
    procs.push(worker.clone());
    reach_the_stand_in(&procs);
    let (guard, handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[FIRST, SECOND], "one", window, cx);
        ws
    });
    super::panes::set_pane_procs_for_test(FIRST, SHELL, thread_with_a_server());
    super::panes::set_pane_procs_for_test(SECOND, OTHER_SHELL, vec![worker]);
    // A window of 860 points, as the other tests of a pane's head have: the head has the room for its words then.
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(860.0), gpui_kit::px(600.0)));
        window.bounds_changed(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    (guard, handle, workspace)
}

/// What a card is drawn in: a window of its own, as the strip and the list float it.
struct Floating(gpui_kit::AnyView);

impl Render for Floating {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl gpui_kit::IntoElement {
        self.0.clone()
    }
}

/// The card that a pane has, drawn in a window of its own: the names of its rows of programs.
fn rows_of_its_card(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId) -> Vec<String> {
    let make = cx
        .update(|cx| workspace.update(cx, |ws, cx| ws.pane_card(pane, cx)))
        .unwrap_or_else(|| panic!("pane {pane} runs something and has a card"));
    let (card, _view) = cx.update(|cx| {
        gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |window, cx| {
            let card = make(window, cx);
            cx.new(|_| Floating(card))
        })
        .expect("a window")
    });
    drawn(cx, card, "tab-card-proc-0-")
}

/// The pointer, put on this point of the window, and the frame drawn for it.
pub(super) fn point_to(cx: &mut TestAppContext, handle: AnyWindowHandle, (x, y): (f32, f32)) {
    cx.update_window(handle, |_, window, cx| {
        let position = gpui_kit::point(gpui_kit::px(x), gpui_kit::px(y));
        window.dispatch_event(
            gpui_kit::PlatformInput::MouseMove(gpui_kit::MouseMoveEvent { position, pressed_button: None, modifiers: gpui_kit::Modifiers::none() }),
            cx,
        );
        window.render_frame(cx);
    })
    .expect("the window is open");
}

pub(super) fn pass(cx: &mut TestAppContext, by: Duration) {
    cx.executor().advance_clock(by);
    crate::widgets::advance_clock(by);
    cx.run_until_parked();
}

#[gpui_kit::test]
fn the_card_of_a_pane_lists_what_runs_in_that_pane_and_nothing_of_its_neighbour(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = two_panes(cx);
    // A frame of the window first: the card is asked how the pane stands, which needs the layout.
    drawn(cx, handle, "pane-proc-");
    assert_eq!(rows_of_its_card(cx, &workspace, SECOND), ["tab-card-proc-0-0"], "the worker of the second pane, and not the agent and the server of the first");
    assert_eq!(rows_of_its_card(cx, &workspace, FIRST).len(), 2, "the agent and the server of the first pane, and not the worker of the second");
}

#[gpui_kit::test]
fn resting_on_the_head_of_a_pane_opens_its_card_after_a_short_rest_and_not_before(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = two_panes(cx);
    // The head of the second pane, and a point of it right of its middle: past the tile and the name, short of the buttons, where nothing of the head has a tip of its own.
    let heads = spots(cx, handle, "pane-head-");
    let head = heads.get(&format!("pane-head-{SECOND}")).copied().expect("the head of the second pane is drawn");
    let at = (head[0] + head[2] * 0.55, head[1] + head[3] / 2.0);
    point_to(cx, handle, at);
    pass(cx, Duration::from_millis(150));
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
    assert!(crate::probe::drawn_of("tab-card-0").is_none(), "a pointer that has hardly stopped opens no card");
    pass(cx, Duration::from_millis(1400));
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
    let has_a_card = cx.update(|cx| workspace.update(cx, |ws, cx| ws.pane_card(SECOND, cx).is_some()));
    assert!(
        crate::probe::drawn_of("tab-card-0").is_some(),
        "a pointer that rests on the head opens the card of its pane (the pane has a card: {has_a_card}; the pointer {at:?}; the heads {heads:?}; the tips drawn {:?})",
        spots(cx, handle, "tooltip")
    );
    let rows = drawn(cx, handle, "tab-card-proc-0-");
    assert_eq!(rows, ["tab-card-proc-0-0"], "and it is the card of that pane: its worker only, not what the first pane runs: {rows:?}");
}

/// A pane that is a plain shell in a folder on the default branch with nothing changed says nothing of itself that its head does not: a card with its name alone is noise, so it has none. On another branch it has a
/// fact (the `Branch` row), and so a card.
#[gpui_kit::test]
fn a_pane_whose_only_fact_is_the_default_branch_has_no_card_and_one_on_another_branch_has_one(cx: &mut TestAppContext) {
    let (_guard, _handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[FIRST, SECOND], "one", window, cx);
        let root = std::path::PathBuf::from("/tmp/work/cursio");
        ws.panes.get_mut(&FIRST).expect("the first pane").project = Some(crate::projects::Found::new(root.clone(), Some("main".to_string())));
        ws.panes.get_mut(&SECOND).expect("the second pane").project = Some(crate::projects::Found::new(root, Some("feature/hover".to_string())));
        ws
    });
    let has_a_card = |cx: &mut TestAppContext, pane: PaneId| cx.update(|cx| workspace.update(cx, |ws, cx| ws.pane_card(pane, cx).is_some()));
    assert!(!has_a_card(cx, FIRST), "the first pane is on the default branch and has no program: the card would be its name alone");
    assert!(has_a_card(cx, SECOND), "the second pane is on another branch, which the card says");
}
