//! The chords of the two references for commands that the window had with no key or with another one (`table.rs`): Control-Command-F for the full screen, Command-N for a
//! new Thread, Command-E for what changed, Option-Command-Return for a pane that floats, Control-Command-I for a recent path and Command-Return for the split along the
//! longer side of a terminal pane. Each is its row's chord and its place on Windows; where a key must NOT be bound is pinned too (a Thread's field and the palette keep
//! Command-Return for themselves).

use super::bindings::bindings;
use super::table::row_of;
use super::windows::{Plan, home_chords, plan_of};
use crate::config::KeysConfig;
use crate::palette::Command;

/// The chords that a command has by default in one context, as the table writes them.
fn chords(id: &str, context: &str) -> Vec<&'static str> {
    let row = row_of(id).unwrap_or_else(|| panic!("{id} is a row of the table"));
    row.binds.iter().filter(|bind| bind.context == context).flat_map(|bind| bind.chords.iter().copied()).collect()
}

/// The bindings of the keymap that Cursio gives, as `chord TAB action TAB context` lines. The kit's loader reads the app's key mapper, so it needs an app.
fn bound(cx: &gpui_kit::TestAppContext) -> Vec<String> {
    cx.update(|cx| bindings(&KeysConfig::default(), cx))
        .iter()
        .map(|binding| {
            let chord = binding.keystrokes().iter().map(|stroke| stroke.inner().unparse(crate::testkit::keys::MAC)).collect::<Vec<_>>().join(" ");
            format!("{chord}\t{}\t{}", binding.action().name(), binding.predicate().map(|predicate| predicate.to_string()).unwrap_or_default())
        })
        .collect()
}

#[test]
fn full_screen_has_control_command_f_wherever_the_keyboard_is_and_the_palette_names_the_row() {
    let row = row_of("toggle-full-screen").expect("a row for the command that the View menu and the palette had with no key");
    assert_eq!(chords("toggle-full-screen", ""), ["ctrl-cmd-f"]);
    assert_eq!(row.contexts().collect::<Vec<_>>(), [""], "the window's own root hears it, as it hears Minimize");
    assert_eq!((row.make)().name(), "cursio::ToggleFullScreen");
    assert_eq!(Command::ToggleFullScreen.key_id(), Some("toggle-full-screen"), "the palette's row shows the key of the row");
    assert_eq!(Command::ToggleFullScreen.shortcut(), Some("\u{2303}\u{2318}F"));
}

#[test]
fn a_new_thread_is_command_n_as_well_as_option_command_n_and_the_hint_stays_option_command_n() {
    assert_eq!(chords("new-thread", "Workspace"), ["alt-cmd-n", "cmd-n"]);
    let row = row_of("new-thread").expect("a row");
    assert_eq!(row.default_chords_as(false)[row.hint], "alt-cmd-n", "the palette and the menus keep showing the chord that they showed");
    assert_eq!(home_chords("new-thread"), ["ctrl-shift-n"], "a PC keeps its own: Control with a letter alone is a program's");
}

#[test]
fn what_changed_is_command_e_as_well_as_option_command_c() {
    assert_eq!(chords("focus-changes", "Workspace"), ["alt-cmd-c", "cmd-e"]);
    let row = row_of("focus-changes").expect("a row");
    assert_eq!(row.default_chords_as(false)[row.hint], "alt-cmd-c");
}

#[test]
fn a_pane_floats_with_option_command_return_as_well_as_control_command_p() {
    assert_eq!(chords("pop-out-pane", "Workspace"), ["ctrl-cmd-p", "alt-cmd-enter"]);
    let row = row_of("pop-out-pane").expect("a row");
    assert_eq!(row.default_chords_as(false)[row.hint], "ctrl-cmd-p");
}

#[test]
fn a_recent_path_is_control_command_i_and_is_heard_with_the_palette_open() {
    let row = row_of("insert-recent-path").expect("a row");
    assert_eq!(chords("insert-recent-path", "Workspace"), ["ctrl-cmd-i"]);
    assert!(!row.quiet, "it is a list as the history is, and takes the place of the list that is open");
    assert_eq!(Command::InsertRecentPath.shortcut(), Some("\u{2303}\u{2318}I"));
}

#[test]
fn the_split_along_the_longer_side_is_command_return_in_a_terminal_pane_only() {
    let row = row_of("split-best-fit").expect("a row for the command that the Shell menu and the palette had with no key");
    assert_eq!(row.contexts().collect::<Vec<_>>(), ["Terminal"], "a Thread's field sends with Command-Return, so the Workspace does not bind it");
    assert_eq!(chords("split-best-fit", "Terminal"), ["cmd-enter"]);
    assert_eq!((row.make)().name(), "cursio::SplitBestFit");
    assert_eq!(Command::SplitBestFit.key_id(), None, "in the palette Command-Return splits the row that is lit, so the row's key is not written beside it there");
}

#[test]
fn on_windows_the_split_has_alt_shift_return_and_the_full_screen_and_the_path_say_why_they_have_no_key() {
    assert_eq!(home_chords("split-best-fit"), ["alt-shift-enter"]);
    for id in ["toggle-full-screen", "insert-recent-path"] {
        assert!(matches!(plan_of(id), Some(Plan::NoKey(_))), "{id} has its reason on Windows");
    }
}

#[gpui_kit::test]
fn the_keymap_binds_each_of_the_chords_where_the_table_says_and_command_return_nowhere_else(cx: &mut gpui_kit::TestAppContext) {
    let keymap = bound(cx);
    for want in [
        "ctrl-cmd-f\tcursio::ToggleFullScreen\t",
        "cmd-n\tcursio::NewThread\tWorkspace",
        "cmd-e\tcursio::FocusChanges\tWorkspace",
        "alt-cmd-enter\tcursio::PopOutPane\tWorkspace",
        "ctrl-cmd-i\tcursio::InsertRecentPath\tWorkspace",
        "cmd-enter\tcursio::SplitBestFit\tTerminal",
    ] {
        assert!(keymap.iter().any(|line| line == want), "{want:?} is not bound: {keymap:#?}");
    }
    let command_return: Vec<&String> = keymap.iter().filter(|line| line.starts_with("cmd-enter\t")).collect();
    assert_eq!(command_return.len(), 1, "the Thread's field and the palette keep Command-Return for themselves: {command_return:?}");
}
