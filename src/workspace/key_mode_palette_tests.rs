//! The palette's line for a key mode (k4 of `build184`): `Key mode: NAME` is among the commands, with what the mode is under it, choosing it turns the
//! mode on in the window the palette is in, and a file that defines no mode has no such line. The window is GPUI's test platform; the pane is a stand-in.
use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::window;
use super::*;
use crate::keymap::listen;
use crate::palette::{Choice, PaletteEvent};
use gpui_kit::TestAppContext;

/// The keys of a file that defines one mode, `panes`, with `h` for Focus pane left, and the key `ctrl-g` that turns it on.
fn keys() -> crate::config::KeysConfig {
    let table: toml::Table = toml::from_str("[[key_mode]]\nname = \"panes\"\n[key_mode.keys]\nh = \"focus-pane-left\"\n").expect("a file that is TOML");
    crate::config::KeysConfig { modes: crate::config::key_modes::KeyModes::read(table.get("key_mode")), ..Default::default() }
}

/// The lines of the palette that turn a key mode on, as title and words under it.
fn lines(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> Vec<(String, Option<String>)> {
    cx.update(|cx| workspace.read(cx).palette_entries(cx))
        .into_iter()
        .filter(|entry| matches!(entry.choice, Choice::KeyMode(_)))
        .map(|entry| (entry.title, entry.detail))
        .collect()
}

#[gpui_kit::test]
fn a_mode_of_the_file_is_a_line_of_the_palette_and_choosing_it_turns_the_mode_on(cx: &mut TestAppContext) {
    listen::reset();
    let (_guard, handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1], "key-mode-palette", window, cx);
        ws.config.keys = keys();
        ws
    });
    cx.update(|cx| crate::app::bind_keys_with(cx, &keys()));
    assert_eq!(lines(cx, &workspace), [("Key mode: panes".to_string(), Some("1 key. Esc leaves it".to_string()))]);

    // What Return on the line says, through the page of a palette that is open (any palette hears it as the window does).
    handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.open_styles(window, cx))).expect("the window is open");
    cx.run_until_parked();
    let palette = workspace.read_with(cx, |ws, _| ws.palette.clone()).expect("a palette is open");
    palette.update(cx, |_, cx| cx.emit(PaletteEvent::Run { choice: Choice::KeyMode("panes".to_string()), alternate: false, other: false }));
    cx.run_until_parked();
    assert_eq!(listen::active_mode(handle), Some("panes".to_string()), "the mode is on in the window");
    assert!(workspace.read_with(cx, |ws, _| ws.palette.is_none()), "and the palette is put away");
}

#[gpui_kit::test]
fn a_window_whose_file_defines_no_mode_has_no_such_line(cx: &mut TestAppContext) {
    let (_guard, _handle, workspace) = window(cx, quiet_workspace);
    assert_eq!(lines(cx, &workspace), Vec::<(String, Option<String>)>::new());
}
