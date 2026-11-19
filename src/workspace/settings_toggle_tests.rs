//! The key that opens the settings closes them when it is pressed again (`build96`, t7; Tern 0.9.8). The palette did this already
//! (`Workspace::toggle_palette`); the settings brought themselves back to the keyboard and stayed. In Cursio the settings are not a window of
//! their own: they are a sheet over the window (`Shell::settings`), so there is one key, one window and one thing that is open or not, and the
//! key closes it only while the sheet HAS the keyboard: a sheet that is open with the keyboard elsewhere is given it back first, as before.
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

pub(super) fn settle(cx: &mut TestAppContext, o: &Opened) {
    let time = Duration::from_millis(600);
    cx.executor().advance_clock(time);
    crate::widgets::advance_clock(time);
    cx.run_until_parked();
    cx.update_window(o.handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
}

pub(super) fn press(cx: &mut TestAppContext, o: &Opened, keys: &str) {
    cx.simulate_keystrokes(o.handle, keys);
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
fn settings_that_are_open_with_the_keyboard_elsewhere_get_it_back_before_the_key_closes_them(cx: &mut TestAppContext) {
    let o = opened(cx);
    press(cx, &o, "cmd-,");
    assert!(settings_open(cx, &o));
    // The keyboard goes to the window behind the sheet (a click there, or a program that took it).
    let local = o.shell.read_with(cx, |shell, _| shell.local());
    o.handle.update(cx, |_, window, cx| local.update(cx, |ws, cx| ws.focus_current(window, cx))).expect("the window is open");
    settle(cx, &o);
    press(cx, &o, "cmd-,");
    assert!(settings_open(cx, &o), "the key gives them the keyboard back and does not close them");
    press(cx, &o, "cmd-,");
    assert!(!settings_open(cx, &o), "and now that they have it, it closes them");
}
