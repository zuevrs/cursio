//! The second chords of five commands of the Mac's table (b3527 to b3531), each beside the first, which stays the one that the palette, the menus and the first cell
//! of the Keyboard page show: Option-Command-W for Close tab, Control-Shift-Page Up and Page Down for Move tab left and right, and Shift-Command-Up and Down for
//! the start and the end of the Thread. They are second chords of the Mac's table only: a PC keeps its own lists (Control-Shift-Page Up and Down are Move tab
//! up and down there), and the Terminal pane keeps Shift-Command-Up and Down for the output of its commands, which the Thread's context never shares a
//! keyboard with. The keymap itself, as GPUI matches a press, is `app/second_chords_keys_tests.rs`.

use super::edit::{clashes, overlap};
use super::table::row_of;
use super::windows::home_chords;
use crate::config::KeysConfig;

/// The chords that a command has by default in one context, as the table writes them.
fn chords(id: &str, context: &str) -> Vec<&'static str> {
    let row = row_of(id).unwrap_or_else(|| panic!("{id} is no command"));
    row.binds.iter().filter(|bind| bind.context == context).flat_map(|bind| bind.chords.iter().copied()).collect()
}

#[test]
fn close_tab_has_option_command_w_after_shift_command_w_and_the_first_is_the_one_that_is_shown() {
    assert_eq!(chords("close-tab", "Workspace"), ["cmd-shift-w", "alt-cmd-w"]);
    assert_eq!(row_of("close-tab").expect("a row").hint, 0, "the chord that the palette and the menus show is the first");
    assert_eq!(home_chords("close-tab"), ["alt-shift-w", "ctrl-f4"], "a PC keeps its own list");
}

/// A guard for the five commands: a second chord that another command of a place that can have the keyboard with it already has would be told on the Keyboard page.
#[test]
fn the_second_chords_clash_with_no_command_that_can_have_the_keyboard_with_them() {
    let pairs: Vec<String> = clashes(&KeysConfig::default()).into_iter().map(|(first, second, chord)| format!("{} and {} on {chord:?}", first.id, second.id)).collect();
    assert!(pairs.is_empty(), "{pairs:?}");
}

#[test]
fn move_tab_left_has_control_shift_page_up_after_its_sign_and_a_pc_gives_that_key_to_move_tab_up() {
    assert_eq!(chords("move-tab-left", "Workspace"), ["ctrl-shift-,", "ctrl-shift-pageup"]);
    assert_eq!(row_of("move-tab-left").expect("a row").hint, 0, "the sign is the chord that is shown");
    assert_eq!(home_chords("move-tab-left"), ["ctrl-shift-,"], "a PC keeps its own list");
    assert_eq!(home_chords("move-tab-up"), ["ctrl-shift-pageup"], "and Page Up is Move tab up there");
}

#[test]
fn move_tab_right_has_control_shift_page_down_after_its_sign_and_a_pc_gives_that_key_to_move_tab_down() {
    assert_eq!(chords("move-tab-right", "Workspace"), ["ctrl-shift-.", "ctrl-shift-pagedown"]);
    assert_eq!(row_of("move-tab-right").expect("a row").hint, 0, "the sign is the chord that is shown");
    assert_eq!(home_chords("move-tab-right"), ["ctrl-shift-."], "a PC keeps its own list");
    assert_eq!(home_chords("move-tab-down"), ["ctrl-shift-pagedown"], "and Page Down is Move tab down there");
}

#[test]
fn the_thread_starts_on_shift_command_up_as_on_home_and_the_pane_keeps_the_same_key_for_the_output_of_its_last_command() {
    assert_eq!(chords("thread-start", "Chat"), ["home", "cmd-shift-up"]);
    assert_eq!(chords("select-last-output", "Terminal"), ["cmd-shift-up"]);
    assert!(!overlap("Chat", "Terminal"), "a pane shows a Thread or a Terminal, so the two contexts never hold the keyboard together and one key may be each one's");
    assert_eq!(row_of("thread-start").expect("a row").hint, 0, "Home is the chord that is shown");
    assert_eq!(home_chords("thread-start"), ["home"], "a PC has Home alone: Command is not a key there");
}

#[test]
fn the_thread_ends_on_shift_command_down_as_on_end_and_the_pane_keeps_the_same_key_for_the_output_under_the_pointer() {
    assert_eq!(chords("thread-end", "Chat"), ["end", "cmd-shift-down"]);
    assert_eq!(chords("select-block-output", "Terminal"), ["cmd-shift-down"]);
    assert_eq!(row_of("thread-end").expect("a row").hint, 0, "End is the chord that is shown");
    assert_eq!(home_chords("thread-end"), ["end"], "a PC has End alone: Command is not a key there");
}
