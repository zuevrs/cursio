//! The lines of the menu bar that no row of the key table runs, and the door to each on Windows, which has no menu bar (k8 of `build205_win_native_keys`). A line that has a
//! row has the key of the Windows table (`keymap/windows.rs`), so the lines to account for are the others. Each is listed here with the palette row that does the same
//! (`palette.rs`, the rows that stand in for the menu among them; that every line has one is `menu_rows_tests`) or the keys of a text field, or is said to be a Mac's own. The
//! list is exact, so that a new line of `set_menus` that has no row of the table is added with its way. The keys that Windows keeps for itself, and Close tab, are here too.

use super::*;
use crate::keymap::table::ROWS;
use crate::palette::Command;
use gpui_kit::{Modifiers, OwnedMenuItem, TestAppContext};

/// The label of each line of the menus that no row of the key table runs, the title of the palette row that is its door (none where the door is not a row), and the way in words.
const LONE: [(&str, &str, &str); 23] = [
    ("About Cursio", "About Cursio", "the palette row that stands in for the menu line"),
    ("Check for Updates…", "Check for updates", "the palette"),
    ("Customize Agents…", "Customize agents...", "the palette"),
    ("Secure Keyboard Entry", "", "a Mac's own: it is the keyboard of that system's password fields, which a Windows window has no such thing as"),
    ("Show All", "", "a Mac's own: the undo of Hide Others, which has no form on Windows"),
    ("Split Best Fit", "Split pane best fit", "the palette"),
    ("Undo", "", "Ctrl+Z in a text field (the component library's key)"),
    ("Redo", "", "Ctrl+Y and Ctrl+Shift+Z in a text field"),
    ("Cut", "", "Ctrl+X and Shift+Delete in a text field"),
    ("Copy", "", "Ctrl+C and Ctrl+Insert in a text field; Ctrl+Shift+C and Ctrl+Insert in a pane"),
    ("Paste", "", "Ctrl+V and Shift+Insert in a text field; Ctrl+Shift+V and Shift+Insert in a pane"),
    ("Select All", "", "Ctrl+A in a text field; Ctrl+Shift+A in a pane"),
    ("Show or Hide Sessions", "Show the sessions of the project", "the palette, and the button of the bar"),
    ("Show or Hide Tab List", "Hide the tab list", "the palette (Show the tab list is its other half), and the button of the list"),
    ("Vertical or Horizontal Tabs", "Switch to vertical tabs", "the palette (Switch to horizontal tabs is its other half), and the button of the bar"),
    ("Customize View…", "Customize view", "the palette"),
    ("Notices", "Notices", "the palette, and the line of the pane head's menu"),
    ("Zoom", "Zoom window", "the palette row that stands in for the menu line; Win+Up and the title bar are the system's"),
    ("Enter Full Screen", "Enter full screen", "the palette (Exit full screen is its other half), which is the one door on Windows; a Mac has the green button as well"),
    ("Welcome and Setup…", "Set up agents", "the palette"),
    ("Open Config File", "Open config file", "the palette row that stands in for the menu line"),
    ("Release Notes", "Release notes", "the palette"),
    ("Copy Version Info", "Copy version info", "the palette"),
];

/// The labels of the lines of a list of menus, with the submenus read as well.
fn labels(items: &[OwnedMenuItem], lone: &mut Vec<String>) {
    for item in items {
        match item {
            OwnedMenuItem::Action { name, action, .. } => {
                if !ROWS.iter().any(|row| (row.make)().partial_eq(action.as_ref())) {
                    lone.push(name.clone());
                }
            }
            OwnedMenuItem::Submenu(menu) => labels(&menu.items, lone),
            OwnedMenuItem::Separator | OwnedMenuItem::SystemMenu(_) => {}
        }
    }
}

#[gpui_kit::test]
fn every_line_of_the_menus_that_no_row_of_the_key_table_runs_has_a_door_on_windows_that_the_list_says(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        set_menus(cx);
    });
    let menus = cx.read(|cx| cx.get_menus()).expect("menus installed");
    let mut lone = Vec::new();
    for menu in &menus {
        labels(&menu.items, &mut lone);
    }
    lone.sort();
    let mut listed: Vec<String> = LONE.iter().map(|(label, _, _)| label.to_string()).collect();
    listed.sort();
    assert_eq!(lone, listed, "the lines of the menus that no row of the key table runs: each needs its door on Windows said in `LONE` (or a row of the table)");
    for (label, title, way) in LONE {
        assert!(way.split_whitespace().count() >= 2, "{label}: the way is said in words");
        if !title.is_empty() {
            assert_eq!(Command::ALL.iter().filter(|row| row.title() == title).count(), 1, "{label}: the palette has one row, `{title}`");
        }
    }
}

/// The keys that Windows keeps for itself (k8): Alt-F4 closes the window, Alt-Space opens its system menu, Alt-Escape sends it behind the others, and Control-Escape opens the Start menu.
/// A pane writes every key to its program, so it took all four (a `\x1b[1;3S` for Alt-F4, and no way to close the window with the keys). It leaves them to the system now, and only on a
/// PC; a key with more held or less, Alt-Enter (the full screen of Windows Terminal, a program's here) and F11 are the program's.
#[test]
fn a_pane_leaves_alt_f4_alt_space_alt_escape_and_control_escape_to_windows_and_writes_the_rest() {
    use crate::keymap::windows::{as_a_pc, left_to_the_system, left_to_the_system_as};
    let held = |control: bool, alt: bool, shift: bool, platform: bool| Modifiers { control, alt, shift, platform, function: false };
    // The key, what is held, and whether Windows has it.
    let table = [
        ("f4", held(false, true, false, false), true),
        ("space", held(false, true, false, false), true),
        ("escape", held(false, true, false, false), true),
        ("escape", held(true, false, false, false), true),
        ("f4", held(false, true, true, false), false),
        ("f4", held(true, true, false, false), false),
        ("f4", held(false, false, false, false), false),
        ("f4", held(true, false, false, false), false),
        ("f4", held(false, true, false, true), false),
        ("space", held(false, true, true, false), false),
        ("space", held(true, true, false, false), false),
        ("space", held(false, false, false, false), false),
        ("escape", held(false, false, false, false), false),
        ("escape", held(true, true, false, false), false),
        ("escape", held(true, false, true, false), false),
        ("enter", held(false, true, false, false), false),
        ("f11", held(false, false, false, false), false),
        ("tab", held(false, true, false, false), false),
    ];
    for (key, modifiers, windows) in table {
        assert_eq!(left_to_the_system_as(true, key, &modifiers), windows, "a PC: {key} with {modifiers:?}");
        assert!(!left_to_the_system_as(false, key, &modifiers), "a Mac leaves nothing to the system here: {key} with {modifiers:?}");
        assert!(!left_to_the_system(key, &modifiers), "the window of a test is a Mac's: {key}");
    }
    as_a_pc(|| assert!(left_to_the_system("f4", &held(false, true, false, false)), "the answer follows the system the window is on"));
    // The pane asks before it writes anything: the question is the first thing its key handler does.
    let view = include_str!("../view.rs");
    let handler = &view[view.find("fn key_down_read").expect("the pane's key handler")..];
    let first = handler.lines().skip(1).find(|line| !line.trim_start().starts_with("//")).expect("a line");
    assert!(first.contains("left_to_the_system("), "the first line of the handler asks the question: {first}");
}

/// Close tab, the menu bar's line with Windows' own key (k8): Ctrl-F4 closes the tab of every Windows program that has tabs, beside Alt-Shift-W that the Mac's Command-Shift-W became; Ctrl-W
/// is not it, for in a pane it is a shell's deletion of a word. The Mac's key is what it was.
#[test]
fn close_tab_has_control_f4_on_windows_beside_its_first_chord_and_control_w_is_the_shells() {
    use crate::keymap::table::row_of;
    use crate::keymap::windows::home_chords;
    assert_eq!(home_chords("close-tab"), ["alt-shift-w", "ctrl-f4"]);
    assert!(!home_chords("close-tab").contains(&"ctrl-w") && !home_chords("close-pane").contains(&"ctrl-w"), "Ctrl-W is the shell's");
    assert_eq!(row_of("close-tab").expect("a row").default_chords(), ["cmd-shift-w"], "a Mac: as it was");
}
