//! The palette's row `New standing agent`: run as the palette runs the one that is picked, it opens the settings on the Automations page with the empty form of a new Automation open, the same door
//! as the bar's `New automation`. The shell is GPUI's test platform over a session that is closed (as in `diagnostics_door_tests`); nothing of the computer is read.

use super::settings_toggle_tests::{opened, settings_open, settle, Opened};
use crate::palette::Command;
use gpui_kit::TestAppContext;

/// What the settings say of themselves, or nothing while they are shut.
fn said(cx: &mut TestAppContext, o: &Opened) -> String {
    o.shell.read_with(cx, |shell, cx| shell.settings_view().map(|view| view.read(cx).describe(cx)).unwrap_or_default())
}

#[gpui_kit::test]
fn the_row_for_a_new_standing_agent_opens_the_automations_page_with_an_empty_form(cx: &mut TestAppContext) {
    let o = opened(cx);
    assert!(!settings_open(cx, &o), "the settings are shut");
    let local = o.shell.read_with(cx, |shell, _| shell.local());
    o.handle.update(cx, |_, window, cx| local.update(cx, |workspace, cx| workspace.run_command(Command::NewStandingAgent, window, cx))).expect("the window is open");
    settle(cx, &o);
    assert!(settings_open(cx, &o), "the row opens the settings");
    let text = said(cx, &o);
    assert!(text.lines().any(|line| line.trim() == "page: schedules"), "on the Automations page: {text}");
    assert!(text.contains("schedule form: new"), "with the form of a new Automation open: {text}");
    assert!(text.contains("name \"\""), "and empty: {text}");
}
