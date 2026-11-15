//! The keyboard of a pane of the Browser that has no page to draw (`build294_browser_is_a_tab`; found by the scripts of the Browser tab, where Cmd D pressed right after
//! `New Browser tab` split nothing). The pane takes the keyboard on the page's handle the moment it is made, and only the live page draws that handle: with the browser being
//! looked for, not running, lost, failed or not there, no element of the frame held it, the path of the keyboard through the window was empty, and every key of the window (Cmd D,
//! Cmd T, Cmd W) was heard by nothing until a click put the keyboard somewhere else. Real keys through GPUI's input path with the app's own key map, in a window of the test
//! platform with stand-in panes: nothing here looks for the person's browser or starts one.
use super::*;
use crate::palette::Command;
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::popover_kit as kit;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};

/// The pane of the tab that the window opens with.
const SHELL: PaneId = 7800;

/// A window of one tab with a shell in it and the app's own key map, in which the Browser is opened as a tab of its own, from the palette's command, while the browser stands as
/// `conn` says; the frames after it are drawn. The state is set before the tab is opened and `browser_follow` leaves a state that is not `Off` alone.
fn opened_while(cx: &mut TestAppContext, conn: Conn) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    let (guard, handle, ws) = kit::window(cx, move |window, cx| {
        crate::app::bind_keys(cx);
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[SHELL], "shell", window, cx);
        ws.browser.conn = conn;
        ws
    });
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(1200.0), gpui_kit::px(700.0)));
        window.render_frame(cx);
    })
    .expect("the window is open");
    handle.update(cx, |_, window, cx| ws.update(cx, |ws, cx| ws.run_command(Command::NewBrowserTab, window, cx))).expect("the window is open");
    cx.run_until_parked();
    crate::workspace::float_window_tests::settle(cx, handle);
    (guard, handle, ws)
}

/// What the keyboard's path through the window holds, as the key map sees it: empty when the keyboard is on a handle that is not in the frame.
fn path_of(cx: &mut TestAppContext, handle: AnyWindowHandle) -> String {
    cx.update_window(handle, |_, window, _| window.context_stack().iter().map(|context| format!("{context:?}")).collect::<Vec<_>>().join(" ")).expect("the window is open")
}

/// The Browser tab that is opened while the browser stands as `conn` says has the keyboard where the window hears it, and Cmd D, the key of Split Right, splits its pane.
fn the_window_hears_its_keys(cx: &mut TestAppContext, standing: &str, conn: Conn) {
    let (_guard, handle, ws) = opened_while(cx, conn);
    let browser = cx.update(|cx| ws.read(cx).front_pane_for_test().expect("a pane in front"));
    assert!(cx.update(|cx| ws.read(cx).is_browser_pane(browser)), "{standing}: the pane in front is the Browser");
    assert!(
        !path_of(cx, handle).is_empty(),
        "{standing}: the keyboard is on a handle that is not in the frame, so the keys of the window are heard by nothing"
    );
    cx.simulate_keystrokes(handle, "cmd-d");
    cx.run_until_parked();
    crate::workspace::float_window_tests::settle(cx, handle);
    let leaves = cx.update(|cx| {
        let ws = ws.read(cx);
        ws.tabs[ws.active].root.leaves()
    });
    assert_eq!(leaves.len(), 2, "{standing}: Cmd D splits the pane of the Browser as it splits a shell: {leaves:?}");
    assert_eq!(leaves[0], browser, "{standing}: the Browser keeps its place and the new pane is beside it");
}

#[gpui_kit::test]
fn the_window_hears_its_keys_in_a_pane_of_the_browser_that_is_looking_for_the_browser(cx: &mut TestAppContext) {
    the_window_hears_its_keys(cx, "looking for the browser", Conn::Starting);
}

#[gpui_kit::test]
fn the_window_hears_its_keys_in_a_pane_of_the_browser_that_is_not_running(cx: &mut TestAppContext) {
    the_window_hears_its_keys(cx, "not running", Conn::Idle);
}

#[gpui_kit::test]
fn the_window_hears_its_keys_in_a_pane_of_the_browser_that_stopped(cx: &mut TestAppContext) {
    the_window_hears_its_keys(cx, "stopped", Conn::Disconnected);
}

#[gpui_kit::test]
fn the_window_hears_its_keys_in_a_pane_of_the_browser_that_did_not_open(cx: &mut TestAppContext) {
    the_window_hears_its_keys(cx, "did not open", Conn::Failed("it did not answer".to_string()));
}

#[gpui_kit::test]
fn the_window_hears_its_keys_in_a_pane_of_the_browser_where_no_browser_is_found(cx: &mut TestAppContext) {
    the_window_hears_its_keys(cx, "no browser found", Conn::NoBrowser(browser::Standing::NotFound));
}
