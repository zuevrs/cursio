//! Cmd [ and Cmd ] in the Browser (`build96`, t10; Tern 0.9.8): while the page or its address bar has the keyboard they are Back and
//! Forward, as the arrows of the toolbar are; with the keyboard in a pane (or anywhere else) they stay Previous Pane and Next Pane. Real keys
//! through GPUI's input path with the app's own key map, in a window with a pane of the Browser on a live page whose commands come out of a channel
//! (as in `navigation_tests`) and a tab of two panes, so that Previous and Next Pane can be seen to have run, or not. The page is in a pane of its own
//! tab (`build294_browser_is_a_tab`), so what takes the keyboard out of it, `Cmd .`, is told here too.
#[cfg(unix)]
use super::*;
#[cfg(unix)]
use crate::workspace::door_tests::{quiet_workspace, tab_of};
#[cfg(unix)]
use crate::workspace::popover_kit as kit;
#[cfg(unix)]
use gpui_kit::test::TestWindowExt as _;
#[cfg(unix)]
use gpui_kit::{AnyWindowHandle, TestAppContext};
#[cfg(unix)]
use std::time::Duration;

#[cfg(unix)]
type Opened = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>, mpsc::Receiver<Cmd>, std::os::unix::net::UnixStream);

/// A window with a pane of the Browser on a live page and one tab of two panes: a shell (7500, in front) and the Browser (7501, beside it).
#[cfg(unix)]
fn open_page(cx: &mut TestAppContext) -> Opened {
    let (out_stream, in_stream) = std::os::unix::net::UnixStream::pair().expect("a socket pair");
    let _ = in_stream.set_nonblocking(true);
    let (tx, rx) = mpsc::channel();
    let conn = Conn::Live(Live {
        link: Arc::new(Link::new(out_stream)),
        out: tx,
        queued: Arc::new(Mutex::new(VecDeque::new())),
        _reading: Task::ready(()),
    });
    let (guard, handle, view) = kit::window(cx, |window, cx| {
        crate::app::bind_keys(cx);
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[7500, 7501], "page", window, cx);
        ws.browser.conn = conn;
        ws.browser.at = At { tab: 1, url: "http://127.0.0.1:3000/".into(), title: "App".into(), loading: false };
        // The pane beside the shell is the Browser; the keyboard stays in the shell, which is in front.
        ws.make_browser(7501, window, cx);
        ws
    });
    (guard, handle, view, rx, in_stream)
}

#[cfg(unix)]
fn settle(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    let time = Duration::from_millis(600);
    cx.executor().advance_clock(time);
    crate::widgets::advance_clock(time);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
}

/// What came out of the receiver since it was last looked at, of the two commands that are about the page's history.
#[cfg(unix)]
fn history(rx: &mpsc::Receiver<Cmd>) -> Vec<Cmd> {
    rx.try_iter().filter(|cmd| matches!(cmd, Cmd::Back | Cmd::Forward)).collect()
}

#[cfg(unix)]
fn front_pane(cx: &mut TestAppContext, view: &Entity<Workspace>) -> PaneId {
    cx.update(|cx| {
        let ws = view.read(cx);
        ws.tabs[ws.active].focused
    })
}

/// The keyboard is given to the pane in front, as a click on it does.
#[cfg(unix)]
fn keyboard_in_the_pane(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>) {
    handle.update(cx, |_, window, cx| view.update(cx, |ws, cx| ws.focus_current(window, cx))).expect("the window is open");
    settle(cx, handle);
}

#[cfg(unix)]
#[gpui_kit::test]
fn with_the_keyboard_in_the_page_the_two_keys_are_back_and_forward(cx: &mut TestAppContext) {
    let (_guard, handle, view, rx, _peer) = open_page(cx);
    settle(cx, handle);
    handle
        .update(cx, |_, window, cx| {
            view.update(cx, |ws, cx| {
                let focus = ws.browser.focus.clone();
                window.focus(&focus, cx);
            })
        })
        .expect("the window is open");
    settle(cx, handle);
    let has = handle.update(cx, |_, window, cx| view.read(cx).browser_has_keyboard(window)).expect("the window is open");
    assert!(has, "the page has the keyboard");
    history(&rx);
    let before = front_pane(cx, &view);
    cx.simulate_keystrokes(handle, "cmd-[");
    assert_eq!(history(&rx), [Cmd::Back], "Cmd-[ in the page is Back");
    cx.simulate_keystrokes(handle, "cmd-]");
    assert_eq!(history(&rx), [Cmd::Forward], "Cmd-] in the page is Forward");
    assert_eq!(front_pane(cx, &view), before, "and neither moved the keyboard from pane to pane");
}

#[cfg(unix)]
#[gpui_kit::test]
fn with_the_keyboard_in_the_address_bar_they_are_back_and_forward_too(cx: &mut TestAppContext) {
    let (_guard, handle, view, rx, _peer) = open_page(cx);
    settle(cx, handle);
    handle.update(cx, |_, window, cx| view.update(cx, |ws, cx| ws.browser_edit_address(window, cx))).expect("the window is open");
    settle(cx, handle);
    let has = handle.update(cx, |_, window, cx| view.read(cx).browser_address_has_keyboard(window, cx)).expect("the window is open");
    assert!(has, "the address bar has the keyboard");
    history(&rx);
    let before = front_pane(cx, &view);
    cx.simulate_keystrokes(handle, "cmd-[");
    assert_eq!(history(&rx), [Cmd::Back], "Cmd-[ in the address bar is Back");
    cx.simulate_keystrokes(handle, "cmd-]");
    assert_eq!(history(&rx), [Cmd::Forward], "Cmd-] in the address bar is Forward");
    assert_eq!(front_pane(cx, &view), before, "and neither moved the keyboard from pane to pane");
}

#[cfg(unix)]
#[gpui_kit::test]
fn with_the_keyboard_in_a_pane_they_are_next_and_previous_pane_and_the_page_hears_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, view, rx, _peer) = open_page(cx);
    keyboard_in_the_pane(cx, handle, &view);
    history(&rx);
    assert_eq!(front_pane(cx, &view), 7500);
    assert!(!handle.update(cx, |_, window, cx| view.read(cx).browser_has_keyboard(window)).expect("the window is open"), "the keyboard is in the shell, not in the page");
    cx.simulate_keystrokes(handle, "cmd-]");
    settle(cx, handle);
    assert_eq!(front_pane(cx, &view), 7501, "Cmd-] is Next Pane: the keyboard went to the pane of the Browser");
    assert_eq!(history(&rx), Vec::<Cmd>::new(), "and the page was asked nothing by the key that brought the keyboard to it");
    // Mended to the new fact (`build294_browser_is_a_tab`): the page is a pane now, so once the keyboard is in it the same chords are the page's (Cmd-[ is Back, as in
    // the first test), and the keyboard is taken out of the page by `Cmd .`, to the pane before it.
    cx.simulate_keystrokes(handle, "cmd-[");
    settle(cx, handle);
    assert_eq!(front_pane(cx, &view), 7501, "Cmd-[ in the page is the page's, and moves nothing");
    assert_eq!(history(&rx), [Cmd::Back]);
    cx.simulate_keystrokes(handle, "cmd-.");
    settle(cx, handle);
    assert_eq!(front_pane(cx, &view), 7500, "Cmd-. gives the keyboard back to the pane before the Browser's");
    assert_eq!(history(&rx), Vec::<Cmd>::new(), "and says nothing to the page");
    cx.simulate_keystrokes(handle, "cmd-[");
    settle(cx, handle);
    assert_eq!(front_pane(cx, &view), 7501, "with the keyboard in the shell, Cmd-[ is Previous Pane, which is the Browser's, the other pane of the tab");
    assert_eq!(history(&rx), Vec::<Cmd>::new(), "and the page was asked nothing");
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_browser_alone_in_its_tab_keeps_the_keyboard_when_cmd_dot_is_pressed(cx: &mut TestAppContext) {
    let (_guard, handle, view, rx, _peer) = open_page(cx);
    // The shell is closed: the Browser is the tab's one pane, and there is no pane before it to give the keyboard to.
    handle.update(cx, |_, window, cx| view.update(cx, |ws, cx| ws.close_pane_by_id(7500, window, cx))).expect("the window is open");
    settle(cx, handle);
    assert_eq!(front_pane(cx, &view), 7501);
    handle.update(cx, |_, window, cx| view.update(cx, |ws, cx| ws.focus_current(window, cx))).expect("the window is open");
    settle(cx, handle);
    history(&rx);
    cx.simulate_keystrokes(handle, "cmd-.");
    settle(cx, handle);
    assert_eq!(front_pane(cx, &view), 7501, "there is nowhere to go");
    assert!(handle.update(cx, |_, window, cx| view.read(cx).browser_has_keyboard(window)).expect("the window is open"), "and the page has the keyboard still");
}
