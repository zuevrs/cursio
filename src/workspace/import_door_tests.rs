//! The door to the import dialog that the palette has (`Import from another terminal...`, found by `import migrate ghostty iterm wezterm alacritty settings colours`). The dialog was reached from the settings' Terminal page
//! and from nowhere else; the palette's row opens the same dialog over whatever stands under it. The row was called `Import theme file...` until b5145, when that name went to the row that takes ONE file
//! (`theme_file_import_tests.rs`). What the palette finds for a person's words is `palette/import_theme_file_tests.rs`'s and `palette/padding_commands_tests.rs`'s; here the row is run as the palette runs the one that is picked,
//! through the workspace and the shell. The shell is GPUI's test platform over a session that is closed, with the app's own keys; the folders that the dialog looks into are a throwaway home's (`probe::lock_window`), and
//! nothing is read from a terminal's file until a person presses Read.

use super::settings_toggle_tests::{opened, settle, Opened};
use crate::palette::Command;
use gpui_kit::TestAppContext;

/// Whether the import dialog stands over the window, as the shell's own dump says it.
fn import_open(cx: &mut TestAppContext, o: &Opened) -> bool {
    o.shell.read_with(cx, |shell, cx| shell.describe(cx)).contains("import: open")
}

#[gpui_kit::test]
fn the_palette_row_for_another_terminal_opens_the_import_dialog(cx: &mut TestAppContext) {
    let o = opened(cx);
    assert!(!import_open(cx, &o), "the dialog is shut");
    let local = o.shell.read_with(cx, |shell, _| shell.local());
    // Mended to the new fact (b5145): the dialog is the row `Import from another terminal...`; `Import theme file...` asks for one file of the system's panel instead.
    o.handle.update(cx, |_, window, cx| local.update(cx, |workspace, cx| workspace.run_command(Command::ImportFromTerminal, window, cx))).expect("the window is open");
    settle(cx, &o);
    assert!(import_open(cx, &o), "the row opens the import dialog");
}
