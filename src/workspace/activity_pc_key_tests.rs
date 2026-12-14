//! The key of the funnel of the tab list on a PC, Control-Shift-I, with the keys of a PC bound (`activity_key_tests` has the Mac's): it reaches the command that turns the filter over,
//! no other command of the PC's table has it, Control-I (the Tab of a pane) is left alone, and the tip of the funnel and the palette's row name the same key. What the key looks like
//! in the tip is for a person to look at.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::window;
use super::*;
use crate::config::TabsLayout;
use crate::keymap::chord::Chord;
use crate::keymap::windows::{ENTRIES, Plan, as_a_pc};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::time::Duration;

type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// A window of one tab with the list at the side and the keys of a PC bound, the keyboard in the pane.
fn open_as_a_pc(cx: &mut TestAppContext) -> Scene {
    let (guard, handle, view) = window(cx, |window, cx| {
        crate::app::bind_keys(cx);
        let mut ws = quiet_workspace(window, cx);
        ws.config.tabs = TabsLayout::Vertical;
        tab_of(&mut ws, &[1], "only", window, cx);
        ws.active = 0;
        ws
    });
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.focus_current(window, cx))).expect("the window is open");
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

/// Every chord of the PC's table, with the command that has it.
fn pc_chords() -> Vec<(&'static str, &'static str)> {
    let mut all = Vec::new();
    for entry in ENTRIES {
        if let Plan::Keys(binds) = &entry.plan {
            for bind in *binds {
                all.extend(bind.chords.iter().map(|chord| (entry.id, *chord)));
            }
        }
    }
    all
}

#[gpui_kit::test]
fn on_a_pc_control_shift_i_turns_the_filter_over_and_control_i_does_nothing_to_it(cx: &mut TestAppContext) {
    as_a_pc(|| {
        let (_guard, handle, view) = open_as_a_pc(cx);
        assert!(!lit(cx, &view));
        cx.simulate_keystrokes(handle, "ctrl-shift-i");
        assert!(lit(cx, &view), "the key lights the funnel");
        cx.simulate_keystrokes(handle, "ctrl-shift-i");
        assert!(!lit(cx, &view), "and the second press puts it out");
        cx.simulate_keystrokes(handle, "ctrl-i");
        assert!(!lit(cx, &view), "Control-I is the Tab of a pane and not the funnel's");
    });
}

#[test]
fn no_other_command_of_a_pc_has_the_key_and_none_has_control_i() {
    let held: Vec<&str> = pc_chords().into_iter().filter(|(_, chord)| *chord == "ctrl-shift-i").map(|(id, _)| id).collect();
    assert_eq!(held, ["toggle-activity"], "the commands that the PC's table gives Control-Shift-I");
    assert!(pc_chords().iter().all(|(_, chord)| *chord != "ctrl-i"), "Control-I is a Tab in a pane: no command of the window takes it");
    let pairs = as_a_pc(|| crate::keymap::edit::clashes(&crate::config::KeysConfig::default()));
    let key = Chord::parse("ctrl-shift-i").expect("a chord");
    assert!(pairs.iter().all(|(_, _, held)| *held != key), "no two commands share it where both can have the keyboard: {pairs:?}");
}

#[test]
fn the_tip_of_the_funnel_and_the_row_of_the_palette_name_the_key_that_does_it() {
    let key = Chord::parse("ctrl-shift-i").expect("a chord");
    as_a_pc(|| {
        assert_eq!(super::sidebar::eye_tip_key(), Some(key.pc_words()), "the tip of the funnel names the key of a PC");
        assert_eq!(Command::ToggleActivity.shortcut().map(str::to_string), super::sidebar::eye_tip_key(), "and it is the key that the palette names beside the command");
    });
    let mac = Chord::parse("alt-cmd-i").expect("a chord");
    assert_eq!(super::sidebar::eye_tip_key(), Some(mac.mac_glyphs()), "a Mac's tip names the Mac's key");
}

#[test]
fn the_line_of_the_funnel_in_the_one_menu_of_the_bar_names_the_key_that_does_it() {
    let line = || super::bar_menu::more_lines(&super::bar_menu::MoreFacts { away: vec!["side-eye"], ..Default::default() }).remove(0);
    as_a_pc(|| {
        assert!(line().keys.is_some(), "the line names a key of a PC");
        assert_eq!(line().keys, Command::ToggleActivity.shortcut(), "and it is the one that the palette names beside the command");
    });
    assert_eq!(line().keys, Command::ToggleActivity.shortcut(), "a Mac's line names the Mac's");
    assert!(line().keys.is_some());
}
