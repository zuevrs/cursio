//! Secure Keyboard Entry and the panel of the Quick Terminal. The panel is a window of its own, and it is where a password is most likely typed while Cursio's window is away, so the ask
//! that holds the keyboard follows the panel as it follows the window: the panel with the keyboard is a key window, the program of its shell that reads a password is the pane in front,
//! and a panel that went away or lost the keyboard holds nothing. The windows are GPUI's test platform's, which has one window in front at a time as the system has: what the tests say about
//! the keyboard is said by putting a window in front, not by a word that every window would hear.

use super::*;
use crate::config::{Config, State};
use crate::quick_terminal::Kept;
use crate::quick_terminal::host::QuickEvent;
use crate::session::Session;
use crate::theme::Appearance;
use gpui_kit::{AnyWindowHandle, TestAppContext};

struct Opened {
    _guard: crate::probe::WindowGuard,
    handle: AnyWindowHandle,
    shell: Entity<Shell>,
}

impl Drop for Opened {
    fn drop(&mut self) {
        crate::notify::pretend_active(None);
        crate::panel::pretend_pointer(None);
        let _ = std::fs::remove_file(Kept::place());
    }
}

fn opened(cx: &mut TestAppContext, config: Config) -> Opened {
    let guard = crate::probe::lock_window();
    let _ = std::fs::remove_file(Kept::place());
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

/// The Quick Terminal is on and the person asked for Secure Keyboard Entry for good.
fn keyed() -> Config {
    let mut config = Config { secure_keyboard_entry: true, ..Config::default() };
    config.quick_terminal.enabled = true;
    config
}

/// The Quick Terminal is on and only the automatic part of Secure Keyboard Entry is, as the file comes.
fn automatic() -> Config {
    let mut config = Config { secure_keyboard_entry: false, auto_secure_input: true, ..Config::default() };
    config.quick_terminal.enabled = true;
    config
}

/// What the window's input says it was asked: the line of `describe`, or nothing when it was never asked.
fn asked(cx: &mut TestAppContext, o: &Opened) -> Option<String> {
    o.shell.read_with(cx, |shell, _| shell.secure.describe())
}

/// A window is put in front, as the system does when the person clicks on it: the one that was in front loses the keyboard and every window is told.
fn in_front(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    cx.update_window(handle, |_, window, _| window.activate_window()).expect("the window is open");
    cx.run_until_parked();
}

/// Nothing is in front: another program has the keyboard.
fn another_program(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    gpui_kit::VisualTestContext::from_window(handle, cx).deactivate_window();
    cx.run_until_parked();
}

/// The key of the whole system, which the palette's line and the harness's `qterm open` come to as well.
fn press(cx: &mut TestAppContext, o: &Opened) {
    o.handle.update(cx, |_, window, cx| o.shell.update(cx, |shell, cx| shell.command(Command::ToggleQuickTerminal, window, cx))).expect("the window is open");
    cx.run_until_parked();
}

/// What the panel's own view says to the shell.
fn hears(cx: &mut TestAppContext, o: &Opened, event: QuickEvent) {
    o.handle.update(cx, |_, window, cx| o.shell.update(cx, |shell, cx| shell.quick_terminal_hears(&event, window, cx))).expect("the window is open");
    cx.run_until_parked();
}

/// The panel's window, which a test that put the panel up has.
fn panel(cx: &mut TestAppContext, o: &Opened) -> AnyWindowHandle {
    o.shell.read_with(cx, |shell, _| shell.quick_terminal_window()).expect("the panel is up")
}

/// The window is sent away, as `hide` does it.
fn hide(cx: &mut TestAppContext, o: &Opened) {
    o.handle.update(cx, |_, window, cx| o.shell.update(cx, |shell, cx| shell.hide(window, cx))).expect("the window is open");
    cx.run_until_parked();
}

#[gpui_kit::test]
fn the_panel_with_the_keyboard_is_covered_while_the_window_is_away_and_is_let_go_when_the_keyboard_leaves_it(cx: &mut TestAppContext) {
    let o = opened(cx, keyed());
    in_front(cx, o.handle);
    assert_eq!(asked(cx, &o).as_deref(), Some("secure input: on (asked 1, let go 0)\n"), "the window has the keyboard, and the key is on");
    hide(cx, &o);
    assert_eq!(asked(cx, &o).as_deref(), Some("secure input: off (asked 1, let go 1)\n"), "a window that is away has no keyboard to hold");
    // The key of the whole system brings the panel over another program: it has the keyboard, and the person types what they type.
    press(cx, &o);
    let up = panel(cx, &o);
    in_front(cx, up);
    assert_eq!(asked(cx, &o).as_deref(), Some("secure input: on (asked 2, let go 1)\n"), "the panel has the keyboard: the ask is made for it, with the window away");
    // The keyboard goes to another program: nothing is held for a password typed there.
    another_program(cx, up);
    assert_eq!(asked(cx, &o).as_deref(), Some("secure input: off (asked 2, let go 2)\n"), "the panel lost the keyboard, and the ask goes with it");
    in_front(cx, up);
    assert_eq!(asked(cx, &o).as_deref(), Some("secure input: on (asked 3, let go 2)\n"), "and comes back with the keyboard");
}

#[gpui_kit::test]
fn a_panel_that_is_put_away_holds_nothing_and_the_window_that_has_the_keyboard_holds_its_own(cx: &mut TestAppContext) {
    let o = opened(cx, keyed());
    in_front(cx, o.handle);
    hide(cx, &o);
    press(cx, &o);
    let up = panel(cx, &o);
    in_front(cx, up);
    assert_eq!(asked(cx, &o).as_deref(), Some("secure input: on (asked 2, let go 1)\n"));
    hears(cx, &o, QuickEvent::Hide);
    assert_eq!(asked(cx, &o).as_deref(), Some("secure input: off (asked 2, let go 2)\n"), "Command and W put the panel away: the ask that stood for it is let go");
    // The window shown and in front again asks for itself, as it did before there was a panel.
    o.handle.update(cx, |_, window, cx| o.shell.update(cx, |shell, cx| shell.show(window, cx))).expect("the window is open");
    in_front(cx, o.handle);
    assert_eq!(asked(cx, &o).as_deref(), Some("secure input: on (asked 3, let go 2)\n"));
}

#[gpui_kit::test]
fn a_program_of_the_panels_shell_that_reads_a_password_is_covered_by_the_automatic_part_while_the_panel_has_the_keyboard(cx: &mut TestAppContext) {
    let o = opened(cx, automatic());
    hide(cx, &o);
    press(cx, &o);
    let up = panel(cx, &o);
    in_front(cx, up);
    assert_eq!(asked(cx, &o), None, "the key of the file is off and nothing waits for a password: nothing is asked");
    let shell = o.shell.read_with(cx, |shell, _| shell.quick_terminal_shell()).expect("the panel has a shell");
    shell.update(cx, |terminal, cx| terminal.hears_password(true, cx));
    cx.run_until_parked();
    assert_eq!(asked(cx, &o).as_deref(), Some("secure input: on (asked 1, let go 0)\n"), "sudo asked in the panel: the ask is made");
    shell.update(cx, |terminal, cx| terminal.hears_password(false, cx));
    cx.run_until_parked();
    assert_eq!(asked(cx, &o).as_deref(), Some("secure input: off (asked 1, let go 1)\n"), "and let go when the program has its password");
    // A program that waits in a panel that has not the keyboard is no reason to hold a keyboard that is another program's.
    shell.update(cx, |terminal, cx| terminal.hears_password(true, cx));
    cx.run_until_parked();
    assert_eq!(asked(cx, &o).as_deref(), Some("secure input: on (asked 2, let go 1)\n"));
    another_program(cx, up);
    assert_eq!(asked(cx, &o).as_deref(), Some("secure input: off (asked 2, let go 2)\n"), "the keyboard is elsewhere: a password typed there is never held up");
}
