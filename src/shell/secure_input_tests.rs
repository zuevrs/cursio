//! The window asks the system for Secure Keyboard Entry as `secure_input::wanted` says, and only when its answer changes: the key of the file
//! turns it on while the window has the keyboard, the window going away (to another program, hidden) lets it go, and a file that says no again
//! lets it go too. The shell is GPUI's test platform over a session that is closed; the system is the recording input (`secure_input::system`
//! gives it in a test: the real calls are not in a test build), which says what it was asked as the line of `describe`.

use super::*;
use crate::config::{Config, State};
use crate::session::Session;
use crate::theme::Appearance;
use gpui_kit::{AnyWindowHandle, TestAppContext};

pub(super) struct Opened {
    _guard: crate::probe::WindowGuard,
    pub(super) handle: AnyWindowHandle,
    shell: Entity<Shell>,
}

/// The window's shell over a workspace that starts nothing (so no pane waits for a password), with this config.
pub(super) fn opened(cx: &mut TestAppContext, config: Config) -> Opened {
    let guard = crate::probe::lock_window();
    crate::welcome_ui::stand_in_agents(Vec::new());
    let (handle, shell) = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |window, cx| {
            let session = Session::connect(false).expect("test session");
            session.close();
            let scheme = crate::theme::schemes::default_for(Appearance::Dark);
            cx.new(|cx| Shell::new(scheme, config, session, State::default(), true, window, cx))
        })
        .expect("a window")
    });
    Opened { _guard: guard, handle, shell }
}

/// The window says that it has the keyboard (`Some(true)`), or that it has not (`Some(false)`), as the system does when another program is
/// in front: the shell is told as it is told by the system.
fn has_the_keyboard(cx: &mut TestAppContext, o: &Opened, yes: bool) {
    crate::notify::pretend_active(Some(yes));
    o.handle.update(cx, |_, window, cx| o.shell.update(cx, |shell, cx| shell.activation_changed(window, cx))).expect("the window is open");
}

/// What the window's input says it was asked: the line of `describe`, or nothing when it was never asked.
fn asked(cx: &mut TestAppContext, o: &Opened) -> Option<String> {
    o.shell.read_with(cx, |shell, _| shell.secure.describe())
}

fn with_the_key_on() -> Config {
    Config { secure_keyboard_entry: true, ..Config::default() }
}

#[gpui_kit::test]
fn a_window_with_the_default_keys_asks_for_nothing_even_with_the_keyboard(cx: &mut TestAppContext) {
    let o = opened(cx, Config::default());
    has_the_keyboard(cx, &o, true);
    assert_eq!(asked(cx, &o), None, "the key is off, and no pane waits for a password");
    has_the_keyboard(cx, &o, false);
    has_the_keyboard(cx, &o, true);
    assert_eq!(asked(cx, &o), None, "and going away and coming back asks for nothing either");
    crate::notify::pretend_active(None);
}

#[gpui_kit::test]
fn the_key_is_on_while_the_window_has_the_keyboard_and_is_let_go_when_it_has_not(cx: &mut TestAppContext) {
    let o = opened(cx, with_the_key_on());
    has_the_keyboard(cx, &o, true);
    assert_eq!(asked(cx, &o).as_deref(), Some("secure input: on (asked 1, let go 0)\n"));
    has_the_keyboard(cx, &o, true);
    has_the_keyboard(cx, &o, true);
    assert_eq!(asked(cx, &o).as_deref(), Some("secure input: on (asked 1, let go 0)\n"), "the same answer is not asked twice");
    has_the_keyboard(cx, &o, false);
    assert_eq!(asked(cx, &o).as_deref(), Some("secure input: off (asked 1, let go 1)\n"), "another program is in front: let go");
    has_the_keyboard(cx, &o, true);
    assert_eq!(asked(cx, &o).as_deref(), Some("secure input: on (asked 2, let go 1)\n"), "and asked again when it comes back");
    crate::notify::pretend_active(None);
}

#[gpui_kit::test]
fn hiding_the_window_lets_go_and_showing_it_asks_again(cx: &mut TestAppContext) {
    let o = opened(cx, with_the_key_on());
    has_the_keyboard(cx, &o, true);
    o.handle.update(cx, |_, window, cx| o.shell.update(cx, |shell, cx| shell.hide(window, cx))).expect("the window is open");
    assert_eq!(asked(cx, &o).as_deref(), Some("secure input: off (asked 1, let go 1)\n"), "a hidden window has no keyboard to protect");
    o.handle.update(cx, |_, window, cx| o.shell.update(cx, |shell, cx| shell.show(window, cx))).expect("the window is open");
    assert_eq!(asked(cx, &o).as_deref(), Some("secure input: on (asked 2, let go 1)\n"));
    crate::notify::pretend_active(None);
}

#[gpui_kit::test]
fn a_file_that_says_no_again_lets_go_and_one_that_says_yes_asks_while_the_window_has_the_keyboard(cx: &mut TestAppContext) {
    let o = opened(cx, Config::default());
    has_the_keyboard(cx, &o, true);
    assert_eq!(asked(cx, &o), None);
    o.handle.update(cx, |_, window, cx| o.shell.update(cx, |shell, cx| shell.apply_config(with_the_key_on(), window, cx))).expect("the window is open");
    assert_eq!(asked(cx, &o).as_deref(), Some("secure input: on (asked 1, let go 0)\n"), "the key was turned on in the file");
    o.handle.update(cx, |_, window, cx| o.shell.update(cx, |shell, cx| shell.apply_config(Config::default(), window, cx))).expect("the window is open");
    assert_eq!(asked(cx, &o).as_deref(), Some("secure input: off (asked 1, let go 1)\n"), "and turned off again");
    crate::notify::pretend_active(None);
}

#[gpui_kit::test]
fn the_ask_is_let_go_when_the_app_ends_and_ending_twice_lets_go_once(cx: &mut TestAppContext) {
    let o = opened(cx, with_the_key_on());
    has_the_keyboard(cx, &o, true);
    o.shell.update(cx, |shell, _| shell.leave_secure_input());
    assert_eq!(asked(cx, &o).as_deref(), Some("secure input: off (asked 1, let go 1)\n"));
    o.shell.update(cx, |shell, _| shell.leave_secure_input());
    assert_eq!(asked(cx, &o).as_deref(), Some("secure input: off (asked 1, let go 1)\n"), "ending twice lets go once");
    crate::notify::pretend_active(None);
}

#[gpui_kit::test]
fn a_window_that_asked_nothing_lets_go_of_nothing_when_the_app_ends(cx: &mut TestAppContext) {
    let o = opened(cx, Config::default());
    o.shell.update(cx, |shell, _| shell.leave_secure_input());
    assert_eq!(asked(cx, &o), None);
}
