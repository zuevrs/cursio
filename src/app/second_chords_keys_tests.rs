//! The second chords of four commands (b3527 to b3531) against the real keymap, as GPUI matches a press in a context: each runs its command where the table says, the first
//! chords still run theirs, the Terminal keeps Shift-Command-Up and Down for the output of its commands where the Thread has them for its ends, and with the palette open the
//! window's own three do nothing. The table's rows are in `keymap/second_chords_tests.rs`.

use super::layout_keys_tests::{bound, runs};
use gpui_kit::TestAppContext;

/// What the keymap runs for the press `words` in `context`, by the action's name.
fn run_by(cx: &mut TestAppContext, words: &str, context: &str) -> Option<String> {
    let press = crate::testkit::keys::parse(words).expect("a keystroke");
    runs(cx, &press, context).map(|action| action.name().to_string())
}

#[gpui_kit::test]
fn close_tab_runs_on_option_command_w_alone_shift_command_w_is_the_windows_and_the_palette_keeps_the_tab_key_quiet(cx: &mut TestAppContext) {
    bound(cx);
    assert_eq!(run_by(cx, "alt-cmd-w", "Workspace").as_deref(), Some("cursio::CloseTab"));
    assert_eq!(run_by(cx, "cmd-shift-w", "Workspace").as_deref(), Some("cursio::CloseWindow"), "Shift-Command-W is the window's, in the window's own keys too");
    assert!(run_by(cx, "alt-cmd-w", "Palette").is_none(), "with the palette open the key does nothing to the tabs behind it");
}

#[gpui_kit::test]
fn move_tab_left_runs_on_control_shift_page_up_and_still_on_its_sign_and_the_palette_keeps_both_quiet(cx: &mut TestAppContext) {
    bound(cx);
    assert_eq!(run_by(cx, "ctrl-shift-pageup", "Workspace").as_deref(), Some("cursio::MoveTabLeft"));
    assert_eq!(run_by(cx, "ctrl-shift-,", "Workspace").as_deref(), Some("cursio::MoveTabLeft"));
    assert!(run_by(cx, "ctrl-shift-pageup", "Palette").is_none(), "with the palette open the key does nothing to the tabs behind it");
}

#[gpui_kit::test]
fn move_tab_right_runs_on_control_shift_page_down_and_still_on_its_sign_and_the_palette_keeps_both_quiet(cx: &mut TestAppContext) {
    bound(cx);
    assert_eq!(run_by(cx, "ctrl-shift-pagedown", "Workspace").as_deref(), Some("cursio::MoveTabRight"));
    assert_eq!(run_by(cx, "ctrl-shift-.", "Workspace").as_deref(), Some("cursio::MoveTabRight"));
    assert!(run_by(cx, "ctrl-shift-pagedown", "Palette").is_none(), "with the palette open the key does nothing to the tabs behind it");
}

#[gpui_kit::test]
fn the_thread_starts_on_shift_command_up_as_on_home_and_a_terminal_keeps_the_key_for_the_output_of_its_last_command(cx: &mut TestAppContext) {
    bound(cx);
    assert_eq!(run_by(cx, "cmd-shift-up", "Chat").as_deref(), Some("cursio::ThreadStart"));
    assert_eq!(run_by(cx, "home", "Chat").as_deref(), Some("cursio::ThreadStart"));
    assert_eq!(run_by(cx, "cmd-shift-up", "Terminal").as_deref(), Some("cursio::SelectLastOutput"));
}

#[gpui_kit::test]
fn the_thread_ends_on_shift_command_down_as_on_end_and_a_terminal_keeps_the_key_for_the_output_under_the_pointer(cx: &mut TestAppContext) {
    bound(cx);
    assert_eq!(run_by(cx, "cmd-shift-down", "Chat").as_deref(), Some("cursio::ThreadEnd"));
    assert_eq!(run_by(cx, "end", "Chat").as_deref(), Some("cursio::ThreadEnd"));
    assert_eq!(run_by(cx, "cmd-shift-down", "Terminal").as_deref(), Some("cursio::SelectBlockOutput"));
}
