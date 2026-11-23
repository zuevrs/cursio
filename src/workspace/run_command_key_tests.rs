//! A key given to a command of the palette that the table of keys has no row written for (b3549): the Keyboard page and the `[keys]` table give it a key, and the window runs the
//! command when the key is pressed, as its row of the palette would. The rows that make this possible are `keymap/commands.rs`; this is the window that hears them.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::window;
use super::*;
use crate::config::KeysConfig;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

fn given(rows: &[(&str, &[&str])]) -> KeysConfig {
    KeysConfig { rows: rows.iter().map(|(id, chords)| (id.to_string(), chords.iter().map(|chord| chord.to_string()).collect())).collect(), ..KeysConfig::default() }
}

fn settle(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    let time = Duration::from_millis(600);
    cx.executor().advance_clock(time);
    crate::widgets::advance_clock(time);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
}

/// A window of one tab whose keys are the table's with what `keys` says, and what the window tells its shell from then on, in words.
fn open(cx: &mut TestAppContext, keys: &KeysConfig) -> (crate::probe::WindowGuard, AnyWindowHandle, Rc<RefCell<Vec<String>>>) {
    let (guard, handle, view) = window(cx, |window, cx| {
        crate::app::bind_keys_with(cx, keys);
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1], "only", window, cx);
        ws.active = 0;
        // A key is heard from where the keyboard is: with nothing focused the window's own keys do not reach the workspace.
        ws.focus_current(window, cx);
        ws
    });
    settle(cx, handle);
    let told: Rc<RefCell<Vec<String>>> = Rc::default();
    let log = told.clone();
    cx.update(|cx| {
        cx.subscribe(&view, move |_, event: &WorkspaceEvent, _| {
            if let WorkspaceEvent::Setting(pick) = event {
                log.borrow_mut().push(format!("{pick:?}"));
            }
        })
        .detach();
    });
    (guard, handle, told)
}

#[gpui_kit::test]
fn a_key_given_to_a_command_that_had_no_row_runs_that_command_and_no_other_key_does(cx: &mut TestAppContext) {
    // Density has no key of its own: it is a line of the palette that turns the spacing of the window between its two ways.
    let (_guard, handle, told) = open(cx, &given(&[("toggle-density", &["ctrl-alt-shift-d"])]));
    cx.simulate_keystrokes(handle, "ctrl-alt-shift-x");
    settle(cx, handle);
    assert!(told.borrow().is_empty(), "a key that nothing has does nothing: {:?}", told.borrow());
    cx.simulate_keystrokes(handle, "ctrl-alt-shift-d");
    settle(cx, handle);
    let heard = told.borrow().clone();
    assert!(heard.len() == 1 && heard[0].starts_with("Density("), "the key ran Toggle density, which asks the shell to write the other spacing: {heard:?}");
    crate::keymap::live::remember(&KeysConfig::default());
}

#[gpui_kit::test]
fn the_key_is_given_no_run_when_the_file_names_none_for_it_and_the_palettes_own_row_still_runs_the_command(cx: &mut TestAppContext) {
    let (_guard, handle, told) = open(cx, &KeysConfig::default());
    cx.simulate_keystrokes(handle, "ctrl-alt-shift-d");
    settle(cx, handle);
    assert!(told.borrow().is_empty(), "Cursio gives the command no key: {:?}", told.borrow());
    // The one door that the palette's row and the key share.
    cx.update_window(handle, |_, window, cx| window.dispatch_action(Box::new(RunCommand(crate::palette::Command::ToggleDensity)), cx)).expect("the window is open");
    settle(cx, handle);
    assert_eq!(told.borrow().len(), 1, "the action runs the command: {:?}", told.borrow());
    crate::keymap::live::remember(&KeysConfig::default());
}
