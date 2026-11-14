//! The window that the keyboard tests of the panels and of the cards over the panes stand in (`scrim_keyboard_*`, `focus_returns_tests`, the tests of the Changes panel): the
//! window itself, with the real keys bound, one tab and the Sessions panel open at the left; where the keyboard is in it; a key pressed through the window's own dispatch; and a
//! frame that is let to settle. They were the fixtures of the Usage foot's tests until the foot left the panel (`build280_subscriptions_place`), and stand here on their own.

use super::panel_foot_tests::seed_panel;
use super::*;
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::popover_kit::window;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};

/// The window, its guard and the workspace in it. The fourth place is empty: it held what the foot was told while the foot was in the panel, and the tests that read this tuple
/// keep their pattern of four.
pub(super) type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>, ());

/// The card, left to arrive: what opens mounts in a moment (`controls::mount`), and what is measured is where it comes to rest.
pub(super) fn settle(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        crate::widgets::advance_clock(Duration::from_millis(600));
        window.render_frame(cx);
    })
    .expect("the window is open");
}

/// The window itself, with the real keys bound, one tab, and the Sessions panel open at the left. The window is the active one, as a person's is: a keyboard that leaves a card is
/// heard only by a window that has it.
pub(super) fn scene(cx: &mut TestAppContext) -> Scene {
    let (guard, handle, workspace) = window(cx, |window, cx| {
        crate::app::bind_keys(cx);
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1], "main", window, cx);
        seed_panel(&mut ws, 6);
        ws.active = 0;
        ws.focus_current(window, cx);
        ws
    });
    cx.update_window(handle, |_, window, cx| {
        window.activate_window();
        window.resize(gpui_kit::size(gpui_kit::px(1320.0), gpui_kit::px(836.0)));
        window.render_frame(cx);
    })
    .expect("the window is open");
    settle(cx, handle);
    (guard, handle, workspace, ())
}

/// Where the keyboard is, as these tests read it.
#[derive(Debug)]
pub(super) struct Keyboard {
    /// The pane that is in front has the keyboard.
    pub(super) in_pane: bool,
    /// The stop of the Tab key that has it, by its name (`controls::stop_here`), when it is on one.
    pub(super) stop: Option<String>,
}

pub(super) fn keyboard(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>) -> Keyboard {
    cx.update_window(handle, |_, window, cx| {
        let ws = workspace.read(cx);
        Keyboard { in_pane: ws.focused_pane().is_some_and(|pane| pane.focus_handle(cx).is_focused(window)), stop: controls::stop_here(window) }
    })
    .expect("the window is open")
}

/// A key as a person presses it, through the window's own dispatch (the bindings first, then the listeners), and the frames after it.
pub(super) fn press(cx: &mut TestAppContext, handle: AnyWindowHandle, keys: &str) {
    cx.update_window(handle, |_, window, cx| {
        window.press(keys, cx);
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    cx.run_until_parked();
}
