//! The key that opens the settings closes them when it is pressed again (`build96`, t7; Tern 0.9.8). The palette did this already
//! (`Workspace::toggle_palette`); the settings brought themselves back to the keyboard and stayed. The settings are a window of their own now (his A1148c, `Shell::settings_window`): one key,
//! one thing that is open or not, and the key closes it only while the window HAS the keyboard (it is pressed in it): a settings window that is open with the keyboard in the first
//! window is brought forward with the keyboard, as before. Keys go to the window that is in front, as the system sends them.
//! The shell is GPUI's test platform over a session that is closed; the keys are the app's own, through the real input path.

use super::*;
use crate::config::{Config, State};
use crate::session::Session;
use crate::shell::Shell;
use crate::theme::Appearance;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::time::Duration;

pub(super) struct Opened {
    _guard: crate::probe::WindowGuard,
    pub(super) handle: AnyWindowHandle,
    pub(super) shell: Entity<Shell>,
}

/// The window's shell over a workspace that starts nothing, with the app's keys and menus.
pub(super) fn opened(cx: &mut TestAppContext) -> Opened {
    opened_with(cx, Config::default())
}

/// The same, with the config that the test says (the page of one agent stands behind a key of it, say).
pub(super) fn opened_with(cx: &mut TestAppContext, config: Config) -> Opened {
    let guard = crate::probe::lock_window();
    crate::welcome_ui::stand_in_agents(Vec::new());
    let (handle, shell) = cx.update(|cx| {
        gpui_kit::init(cx);
        crate::app::bind_keys(cx);
        crate::app::set_menus(cx);
        gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |window, cx| {
            let session = Session::connect(false).expect("test session");
            session.close();
            let scheme = crate::theme::schemes::default_for(Appearance::Dark);
            cx.new(|cx| Shell::new(scheme, config, session, State::default(), true, window, cx))
        })
        .expect("a window")
    });
    let o = Opened { _guard: guard, handle, shell };
    settle(cx, &o);
    o
}

/// The window of the settings, while it is open.
pub(super) fn settings_handle(cx: &mut TestAppContext) -> Option<AnyWindowHandle> {
    cx.read(crate::shell::settings_window::open_handle)
}

/// The windows have a frame drawn: the first, and the settings window when it is open.
pub(super) fn settle(cx: &mut TestAppContext, o: &Opened) {
    let time = Duration::from_millis(600);
    cx.executor().advance_clock(time);
    crate::widgets::advance_clock(time);
    cx.run_until_parked();
    cx.update_window(o.handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
    if let Some(settings) = settings_handle(cx) {
        let _ = cx.update_window(settings, |_, window, cx| window.render_frame(cx));
    }
}

/// A key through the real input path, to the window that is in front: the system sends a key to the window that has the keyboard, and a test that opens the settings window and
/// presses the key again presses it in that window.
pub(super) fn press(cx: &mut TestAppContext, o: &Opened, keys: &str) {
    let front = cx.read(|cx| cx.active_window()).unwrap_or(o.handle);
    cx.simulate_keystrokes(front, keys);
    settle(cx, o);
}

pub(super) fn settings_open(cx: &mut TestAppContext, o: &Opened) -> bool {
    o.shell.read_with(cx, |shell, _| shell.settings_view().is_some())
}

#[gpui_kit::test]
fn the_settings_key_pressed_again_closes_the_settings(cx: &mut TestAppContext) {
    let o = opened(cx);
    press(cx, &o, "cmd-,");
    assert!(settings_open(cx, &o), "Cmd-, opens the settings");
    press(cx, &o, "cmd-,");
    assert!(!settings_open(cx, &o), "Cmd-, again closes them");
    press(cx, &o, "cmd-,");
    assert!(settings_open(cx, &o), "and once more opens them");
}

#[gpui_kit::test]
fn a_settings_window_that_is_open_with_the_keyboard_elsewhere_gets_it_back_before_the_key_closes_it(cx: &mut TestAppContext) {
    let o = opened(cx);
    press(cx, &o, "cmd-,");
    assert!(settings_open(cx, &o));
    // The keyboard goes to the first window (a click there, or a program that took it): the settings window stays open and is behind.
    let local = o.shell.read_with(cx, |shell, _| shell.local());
    o.handle
        .update(cx, |_, window, cx| {
            window.activate_window();
            local.update(cx, |ws, cx| ws.focus_current(window, cx))
        })
        .expect("the window is open");
    settle(cx, &o);
    assert_eq!(cx.read(|cx| cx.active_window()), Some(o.handle), "the first window is in front");
    press(cx, &o, "cmd-,");
    assert!(settings_open(cx, &o), "the key brings the settings window forward with the keyboard and does not close it");
    assert_eq!(cx.read(|cx| cx.active_window()), settings_handle(cx), "the settings window is in front");
    press(cx, &o, "cmd-,");
    assert!(!settings_open(cx, &o), "and now that it has the keyboard, the key closes it");
}
