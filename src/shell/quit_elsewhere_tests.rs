//! A Quit pressed in a window that has none of its own is the first window's Quit (`quit_elsewhere.rs`). The settings window, the window of an agent taken out and the Quick Terminal's panel
//! used to quit the app at once, with none of the questions that the first window asks; now the first window is asked and answers as it does for its own press: a line, the window
//! comes forward to show it, and the app stays; so does the line of the menu bar's list. Where nothing is at stake the window is not brought forward for it. The shell is GPUI's test platform over a session that is closed; the
//! question that stands in for them all is the one about the program of the Quick Terminal's shell, which asks while a run is scripted too. No test ends the app: `Shell::quit_now` ends
//! every forward of the process.

use super::quick_terminal_quit_tests::{Opened, opened, press, runs};
use super::*;
use gpui_kit::{AnyWindowHandle, TestAppContext};

/// The settings window, made by the first window, with the keyboard.
fn settings_in_front(cx: &mut TestAppContext, o: &Opened) -> AnyWindowHandle {
    o.handle.update(cx, |_, window, cx| o.shell.update(cx, |shell, cx| shell.open_settings(window, cx))).expect("the window is open");
    cx.run_until_parked();
    let settings = cx.read(super::settings_window::open_handle).expect("the settings have a window");
    assert_eq!(cx.read(|cx| cx.active_window()), Some(settings), "the settings window has the keyboard");
    settings
}

/// The first window is out of sight, as a window that stays at hand is when it is sent away.
fn first_window_away(cx: &mut TestAppContext, o: &Opened) {
    o.shell.update(cx, |shell, _| shell.visible = false);
}

fn first_window_is_shown(cx: &mut TestAppContext, o: &Opened) -> bool {
    o.shell.read_with(cx, |shell, _| shell.visible)
}

/// Every note that a pane of the first window says: what stands asked.
fn notes(cx: &mut TestAppContext, o: &Opened) -> Vec<String> {
    o.shell.read_with(cx, |shell, cx| shell.local().read(cx).notes_for_test())
}

/// What the first window does for a Quit that was pressed elsewhere, up to the end: whether it put a question.
fn asks(cx: &mut TestAppContext, o: &Opened) -> bool {
    o.handle.update(cx, |_, window, cx| o.shell.update(cx, |shell, cx| shell.asks_for_a_quit_from_elsewhere(window, cx))).expect("the window is open")
}

#[gpui_kit::test]
fn a_quit_pressed_in_the_settings_window_asks_what_the_first_window_asks_and_brings_it_forward(cx: &mut TestAppContext) {
    let o = opened(cx);
    cx.update(route_quit);
    press(cx, &o);
    runs(cx, &o, "sleep");
    let settings = settings_in_front(cx, &o);
    first_window_away(cx, &o);
    // The app's own Quit, with the keyboard in the settings window: no handler there, so the app's answer is what is asked.
    cx.dispatch_action(settings, Quit);
    let said = notes(cx, &o);
    assert!(said.len() == 1 && said[0].contains("quick terminal"), "the question stands in the first window: {said:?}");
    assert!(first_window_is_shown(cx, &o), "and the first window comes forward, where the line is read");
}

#[gpui_kit::test]
fn the_quit_of_the_menu_bar_asks_in_a_window_that_comes_forward_to_show_it(cx: &mut TestAppContext) {
    let o = opened(cx);
    press(cx, &o);
    runs(cx, &o, "sleep");
    first_window_away(cx, &o);
    o.handle.update(cx, |_, window, cx| o.shell.update(cx, |shell, cx| shell.command(Command::Quit, window, cx))).expect("the window is open");
    let said = notes(cx, &o);
    assert!(said.len() == 1 && said[0].contains("quick terminal"), "the question stands in the first window: {said:?}");
    assert!(first_window_is_shown(cx, &o), "and the window is brought to the person, who may have pressed the line with it out of sight");
}

#[gpui_kit::test]
fn where_nothing_is_at_stake_the_first_window_asks_nothing_and_does_not_come_forward(cx: &mut TestAppContext) {
    let o = opened(cx);
    press(cx, &o);
    first_window_away(cx, &o);
    assert!(!asks(cx, &o), "a shell at its prompt loses nothing");
    assert!(notes(cx, &o).is_empty(), "no question stands: {:?}", notes(cx, &o));
    assert!(!first_window_is_shown(cx, &o), "the window is not brought forward for an end that asks nothing");
    runs(cx, &o, "sleep");
    assert!(asks(cx, &o), "a program runs in the panel: the quit waits for the press that answers");
    assert!(first_window_is_shown(cx, &o), "and then the window comes forward");
}
