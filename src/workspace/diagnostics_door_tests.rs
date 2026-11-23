//! The door to the Diagnostics page that Rex Beta has on `cmd+shift+,` (`client.diagnostics`, "opens Diagnostics"): the settings open on that page from the key,
//! whichever page they stood on, and the key says where to go and does not put them away as Cmd-, does when it is pressed again. The palette's row opens the same
//! page (what the palette finds for a person's words is `palette/open_diagnostics_tests.rs`'s; here the row is run as the palette runs the one that is picked). The
//! shell is GPUI's test platform over a session that is closed, with the app's own keys, through the real input path (as in `settings_toggle_tests`); the page is
//! told what it found by a test alone, so nothing of the computer is read.

use super::settings_toggle_tests::{opened, press, settings_open, settle, Opened};
use crate::palette::Command;
use gpui_kit::TestAppContext;

/// The name of the page that the settings show, as their own dump says it (`page: diagnostics`), or none while they are shut.
fn page(cx: &mut TestAppContext, o: &Opened) -> String {
    let text = o.shell.read_with(cx, |shell, cx| shell.settings_view().map(|view| view.read(cx).describe(cx)).unwrap_or_default());
    text.lines().find_map(|line| line.trim().strip_prefix("page: ").map(str::to_string)).unwrap_or_default()
}

#[gpui_kit::test]
fn the_diagnostics_key_opens_the_settings_on_the_diagnostics_page(cx: &mut TestAppContext) {
    let o = opened(cx);
    assert!(!settings_open(cx, &o), "the settings are shut");
    press(cx, &o, "cmd-shift-,");
    assert!(settings_open(cx, &o), "the key opens the settings");
    assert_eq!(page(cx, &o), "diagnostics", "on the Diagnostics page");
}

#[gpui_kit::test]
fn the_key_takes_settings_that_are_open_to_the_page_and_does_not_put_them_away(cx: &mut TestAppContext) {
    let o = opened(cx);
    press(cx, &o, "cmd-,");
    assert!(settings_open(cx, &o), "the settings are open");
    assert_ne!(page(cx, &o), "diagnostics", "on another page than the Diagnostics");
    press(cx, &o, "cmd-shift-,");
    assert_eq!(page(cx, &o), "diagnostics", "the key took them to the page");
    press(cx, &o, "cmd-shift-,");
    assert!(settings_open(cx, &o), "asked again it does not put them away, as Cmd-, does");
    assert_eq!(page(cx, &o), "diagnostics");
    press(cx, &o, "escape");
    assert!(!settings_open(cx, &o), "and the keyboard is in them: Escape puts them away");
}

#[gpui_kit::test]
fn the_palette_row_for_diagnostics_opens_the_same_page(cx: &mut TestAppContext) {
    let o = opened(cx);
    assert!(!settings_open(cx, &o), "the settings are shut");
    let local = o.shell.read_with(cx, |shell, _| shell.local());
    o.handle.update(cx, |_, window, cx| local.update(cx, |workspace, cx| workspace.run_command(Command::OpenDiagnostics, window, cx))).expect("the window is open");
    settle(cx, &o);
    assert!(settings_open(cx, &o), "the row opens the settings");
    assert_eq!(page(cx, &o), "diagnostics", "on the Diagnostics page, as the key does");
}
