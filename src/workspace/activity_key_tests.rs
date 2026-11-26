//! The key of the funnel of the tab list (b2515): Option-Command-I on a Mac and Control-Shift-I on a PC turn the filter over, `Show only what the agents do in the tab list`, as the palette's row and the
//! funnel do, where the tabs stand in the list at the side; with the tabs along the top there is no funnel, and the key does nothing. The rows of the table (`keymap/table.rs`, `keymap/windows.rs`) are
//! read here for what the key is on each system and that the palette says it; the window is GPUI's test platform with the app's own keys.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::window;
use super::*;
use crate::config::TabsLayout;
use crate::keymap::{table, windows};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::time::Duration;

type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

fn open(cx: &mut TestAppContext, layout: TabsLayout) -> Scene {
    let (guard, handle, view) = window(cx, |window, cx| {
        crate::app::bind_keys(cx);
        let mut ws = quiet_workspace(window, cx);
        ws.config.tabs = layout;
        tab_of(&mut ws, &[1], "only", window, cx);
        ws.active = 0;
        ws
    });
    // The key is pressed with the keyboard in the pane and the window drawn, as a person presses it: the window's keys are heard from the pane that has the keyboard.
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |ws, cx| ws.focus_current(window, cx));
    })
    .expect("the window is open");
    let time = Duration::from_millis(600);
    cx.executor().advance_clock(time);
    crate::widgets::advance_clock(time);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
    (guard, handle, view)
}

fn lit(cx: &mut TestAppContext, view: &Entity<Workspace>) -> bool {
    cx.update(|cx| view.read(cx).sidebar.activity)
}

#[test]
fn the_row_has_its_own_key_on_each_system_and_the_palette_says_it() {
    let row = table::row_of("toggle-activity").expect("the funnel of the tab list has a row");
    assert_eq!(row.binds.first().map(|bind| bind.chords), Some(&["alt-cmd-i"][..]), "a Mac: Command-I is the Thread's Italic, so the key has Option with it");
    assert_eq!(windows::home_chords("toggle-activity"), ["ctrl-shift-i"], "a PC: Control-I is the Tab of a pane, so the key has Shift with it");
    assert_eq!(Command::ToggleActivity.bind_id(), Some("toggle-activity"), "the palette's command and the row are one");
    assert!(Command::ToggleActivity.has_rebindable_key());
    assert_eq!(Command::ToggleActivity.shortcut(), Some("\u{2325}\u{2318}I"), "the palette says the key beside the command");
}

#[test]
fn no_other_command_has_the_key_and_the_thread_s_italic_is_not_taken() {
    let row = table::row_of("toggle-activity").expect("a row");
    let chord = crate::keymap::chord::Chord::parse("alt-cmd-i").expect("a chord");
    let others = crate::keymap::edit::clashes(&crate::config::KeysConfig::default());
    assert!(others.iter().all(|(first, second, held)| (first.id != row.id && second.id != row.id) || *held != chord), "{others:?}");
    let italic = crate::keymap::chord::Chord::parse("cmd-i").expect("a chord");
    assert!(
        table::all().iter().flat_map(|other| other.binds.iter()).flat_map(|bind| bind.chords.iter()).all(|held| crate::keymap::chord::Chord::parse(held).as_ref() != Some(&italic)),
        "Command-I stays the field's"
    );
}

#[gpui_kit::test]
fn the_key_turns_the_filter_over_where_the_list_is_at_the_side(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, TabsLayout::Vertical);
    assert!(!lit(cx, &view));
    cx.simulate_keystrokes(handle, "cmd-alt-i");
    assert!(lit(cx, &view), "the key lights the funnel");
    cx.simulate_keystrokes(handle, "cmd-alt-i");
    assert!(!lit(cx, &view), "and the second press puts it out");
}

#[gpui_kit::test]
fn with_the_tabs_along_the_top_there_is_no_funnel_and_the_key_does_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, TabsLayout::Horizontal);
    cx.simulate_keystrokes(handle, "cmd-alt-i");
    assert!(!lit(cx, &view), "the filter that nobody can see is not turned over");
}
