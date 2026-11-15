//! What the window tells the roster over a Manager's field of the helpers whose Thread has not come up (`Workspace::starting_helpers`, read by `chat_family`): a helper is told as
//! starting once its start has gone on as long as the Thread's own line of it waits, never before (a helper that comes up at once shows no word of it), with the first install of its
//! agent's adapter named where that is what it waits for; a helper that is up, and a pane that is no Thread, are not told as starting. The clock is pinned and moved by hand.

use super::*;
use crate::chat::Event as Said;
use crate::workspace::door_tests::{pane_info, quiet_workspace, tab_of};
use crate::workspace::popover_kit::window;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::TestAppContext;
use std::time::Duration;

/// A helper pane started by the Manager `parent`, running `process` and named `name`.
fn helper_of(parent: PaneId, id: PaneId, process: &str, name: &str) -> PaneInfo {
    PaneInfo { parent: Some(parent), process: process.to_string(), name: Some(name.to_string()), ..pane_info(id) }
}

fn hello(ready: bool) -> Said {
    Said::Hello { who: "omp".into(), cwd: "/w".into(), ready, session: None }
}

/// A window whose tab 0 is the Manager in pane 4, with the helpers `ids` adopted as its own (`LAUNCHED_FROM` and after), each a pane the server does not know.
fn manager_with(cx: &mut TestAppContext, ids: &[PaneId]) -> (crate::probe::WindowGuard, Entity<Workspace>) {
    let (guard, handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.config.orchestration.helpers_open = crate::config::HelpersOpen::Beside;
        tab_of(&mut ws, &[4], "omp", window, cx);
        ws.active = 0;
        ws
    });
    for id in ids {
        cx.update_window(handle, |_, window, cx| {
            workspace.update(cx, |ws, cx| {
                ws.adopt(&helper_of(4, *id, "omp", &format!("omp-{id}")), window, cx);
                ws.session.unregister(*id);
            });
            window.render_frame(cx);
        })
        .unwrap();
    }
    (guard, workspace)
}

/// What the pane's Thread hears from its agent's program.
fn tell(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId, events: &[Said]) {
    let terminal = cx.update(|cx| workspace.read(cx).panes[&pane].terminal.clone());
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.hears(events, cx)));
}

/// The helpers that the roster over pane 4's field is told are starting.
fn starting(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> Vec<(u32, Option<String>)> {
    cx.update(|cx| workspace.read(cx).chat_family(4, cx).starting)
}

#[gpui_kit::test]
fn a_helper_whose_thread_is_still_starting_is_told_as_starting_after_the_two_seconds_and_not_before(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let helper = crate::wire::LAUNCHED_FROM;
    let (_guard, workspace) = manager_with(cx, &[helper]);
    tell(cx, &workspace, helper, &[Said::Reset, hello(false)]);
    // The helper is listed, and is not told as starting at the moment its start begins: a start that comes up at once says nothing.
    assert_eq!(cx.update(|cx| workspace.read(cx).chat_family(4, cx).kids.len()), 1);
    if !crate::widgets::deterministic_clock() {
        assert_eq!(starting(cx, &workspace), Vec::<(u32, Option<String>)>::new(), "a start that is only begun");
        crate::widgets::advance_clock(crate::family::STARTING_AFTER - Duration::from_millis(1));
        assert_eq!(starting(cx, &workspace), Vec::<(u32, Option<String>)>::new(), "a hair before the Thread's own line comes");
        crate::widgets::advance_clock(Duration::from_millis(1));
    }
    assert_eq!(starting(cx, &workspace), vec![(helper, None)], "the start has gone on as long as the Thread's own line of it waits");
    // The agent says it is ready: the row says what it did, as it always did.
    tell(cx, &workspace, helper, &[hello(true)]);
    assert_eq!(starting(cx, &workspace), Vec::<(u32, Option<String>)>::new());
}

#[gpui_kit::test]
fn a_start_that_waits_for_the_first_install_of_the_adapter_says_so_with_the_words_of_the_threads_own_line(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let helper = crate::wire::LAUNCHED_FROM;
    let (_guard, workspace) = manager_with(cx, &[helper]);
    tell(cx, &workspace, helper, &[Said::Reset, hello(false), Said::Preparing { who: "omp".into(), secs: 3 }]);
    crate::widgets::advance_clock(crate::family::STARTING_AFTER);
    // The words are the ones that the Thread's own line of the start and the card of a switch say (`adapters::preparing_line`), not words of the row's own.
    assert_eq!(starting(cx, &workspace), vec![(helper, Some(crate::adapters::preparing_line("omp", 3)))]);
    // The first `Hello` of the agent ends the install: the start goes on without that line.
    tell(cx, &workspace, helper, &[hello(false)]);
    assert_eq!(starting(cx, &workspace), vec![(helper, None)]);
}

#[gpui_kit::test]
fn a_pane_that_is_no_thread_is_not_told_as_starting(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (thread, shell) = (crate::wire::LAUNCHED_FROM, crate::wire::LAUNCHED_FROM + 1);
    let (_guard, workspace) = manager_with(cx, &[thread, shell]);
    tell(cx, &workspace, thread, &[Said::Reset, hello(false)]);
    crate::widgets::advance_clock(crate::family::STARTING_AFTER);
    assert_eq!(cx.update(|cx| workspace.read(cx).chat_family(4, cx).kids.len()), 2);
    assert_eq!(starting(cx, &workspace), vec![(thread, None)], "the pane that is an agent's own screen has no start of a Thread to tell");
}
