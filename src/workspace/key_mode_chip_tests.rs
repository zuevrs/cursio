//! The chip of a key mode in the bar (`key_mode_chip.rs`, k2 of `build184`): it is drawn while a mode of `[[key_mode]]` is on in the window and not otherwise,
//! it stands in the bar, and a press on it is a way out of the mode. The keys of a mode, and what they do, are `app::mode_tests` and `keymap::modes_tests`.
use crate::keymap::listen;
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::popover_kit::{click, drawn, spots, window};
use crate::workspace::*;
use gpui_kit::{AnyWindowHandle, TestAppContext};

/// The keys of a file that defines one mode, `panes`, with `h` for Focus pane left.
fn keys() -> crate::config::KeysConfig {
    let table: toml::Table = toml::from_str("[[key_mode]]\nname = \"panes\"\n[key_mode.keys]\nh = \"focus-pane-left\"\n").expect("a file that is TOML");
    crate::config::KeysConfig { modes: crate::config::key_modes::KeyModes::read(table.get("key_mode")), ..Default::default() }
}

/// A window of one tab and one pane (a stand-in: nothing runs in it) with the keys of `keys()` bound as the app binds them.
fn bar_window(cx: &mut TestAppContext) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    listen::reset();
    let (guard, handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1], "key-mode-chip", window, cx);
        ws
    });
    cx.update(|cx| crate::app::bind_keys_with(cx, &keys()));
    (guard, handle, workspace)
}

#[gpui_kit::test]
fn the_chip_stands_in_the_bar_only_while_a_mode_is_on_and_a_press_on_it_leaves_the_mode(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = bar_window(cx);
    assert!(drawn(cx, handle, "key-mode-chip").is_empty(), "no mode is on: no chip");
    assert_eq!(cx.read(|cx| workspace.read(cx).key_mode_report()), "", "and a script is told nothing");

    assert!(cx.update(|cx| listen::enter_mode(handle, "panes", cx)), "the file defines the mode");
    cx.run_until_parked();
    let at = spots(cx, handle, "key-mode-chip");
    let [_, top, _, height] = *at.get("key-mode-chip").unwrap_or_else(|| panic!("the chip is drawn while the mode is on: {at:?}"));
    assert!(top >= 0.0 && top + height <= BAR_HEIGHT, "it stands in the bar, not under it: {at:?}");
    let report = cx.read(|cx| workspace.read(cx).key_mode_report());
    assert!(report.starts_with("key mode: panes\n"), "{report}");

    click(cx, handle, "key-mode-chip", "key-mode-chip");
    assert_eq!(listen::active_mode(handle), None, "a press on the chip leaves the mode");
    assert!(drawn(cx, handle, "key-mode-chip").is_empty(), "and the chip goes with it");
    assert_eq!(cx.read(|cx| workspace.read(cx).key_mode_report()), "");
}

#[gpui_kit::test]
fn a_mode_that_the_file_no_longer_defines_leaves_no_chip(cx: &mut TestAppContext) {
    let (_guard, handle, _workspace) = bar_window(cx);
    assert!(cx.update(|cx| listen::enter_mode(handle, "panes", cx)));
    cx.run_until_parked();
    assert_eq!(drawn(cx, handle, "key-mode-chip"), ["key-mode-chip"]);
    cx.update(|_| crate::keymap::live::remember(&crate::config::KeysConfig::default()));
    assert!(drawn(cx, handle, "key-mode-chip").is_empty(), "the file was changed and the mode is not in it: nothing says it is on");
}
