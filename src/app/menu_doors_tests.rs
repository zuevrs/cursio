//! The lines of the menu bar that no row of the key table runs, and the door to each on Windows, which has no menu bar (k8 of `build205_win_native_keys`). A line that has a
//! row has the key of the Windows table (`keymap/windows.rs`), so the lines to account for are the others. Each is listed here with the palette row that does the same
//! (`palette.rs`, the rows that stand in for the menu among them; that every line has one is `menu_rows_tests`) or the keys of a text field, or is said to be a Mac's own. The
//! list is exact, so that a new line of `set_menus` that has no row of the table is added with its way. The keys that Windows keeps for itself, and Close tab, are here too.

use super::*;
use crate::keymap::table::ROWS;
use crate::palette::Command;
use gpui_kit::{Modifiers, OwnedMenuItem, TestAppContext};

/// The label of each line of the menus that no row of the key table runs, the title of the palette row that is its door (none where the door is not a row), and the way in words.
/// Two lines left this list when the table took a row for each (Split Best Fit, Enter Full Screen); Windows has its key or its reason for them in `keymap/windows.rs`.
// MENDED to the new fact (b5152): twenty-three, with Close Other Panes of the Shell menu, which asks for the palette's made row (the table has no row of its own for it).
// MENDED to the new fact again: twenty-four, with Stop the Agent of the Edit menu, which has no key and whose door is the palette row of the same words.
const LONE: [(&str, &str, &str); 24] = [
    ("About Cursio", "About Cursio", "the palette row that stands in for the menu line"),
    ("Check for Updates…", "Check for updates", "the palette"),
    ("Customize Agents…", "Customize agents\u{2026}", "the palette"),
    ("Secure Keyboard Entry", "", "a Mac's own: it is the keyboard of that system's password fields, which a Windows window has no such thing as"),
    ("Show All", "", "a Mac's own: the undo of Hide Others, which has no form on Windows"),
    ("Undo", "", "Ctrl+Z in a text field (the component library's key)"),
    ("Redo", "", "Ctrl+Y and Ctrl+Shift+Z in a text field"),
    ("Cut", "", "Ctrl+X and Shift+Delete in a text field"),
    ("Copy", "", "Ctrl+C and Ctrl+Insert in a text field; Ctrl+Shift+C and Ctrl+Insert in a pane"),
    ("Paste", "", "Ctrl+V and Shift+Insert in a text field; Ctrl+Shift+V and Shift+Insert in a pane"),
    ("Select All", "", "Ctrl+A in a text field; Ctrl+Shift+A in a pane"),
    ("Show or Hide Sessions", "Show the sessions of the project", "the palette, and the button of the bar"),
    ("Show or Hide Tab List", "Hide the tab list", "the palette (Show the tab list is its other half), and the button of the list"),
    ("Customize View…", "Customize view", "the palette"),
    ("Notices", "Notices", "the palette, and the line of the pane head's menu"),
    ("Zoom", "Zoom window", "the palette row that stands in for the menu line; Win+Up and the title bar are the system's"),
    // Mended to the new fact: the Help menu names the first screen as the palette does (`Set up agents`), where it said `Welcome and Setup`.
    ("Set Up Agents…", "Set up agents", "the palette"),
    ("Cursio Guide", "Open the guide", "the palette"),
    ("Open Settings File", "Open settings file", "the palette row that stands in for the menu line"),
    ("Release Notes", "Release notes", "the palette"),
    ("Copy Version Info", "Copy version info", "the palette"),
    ("Copy Recent Events", "Copy recent events", "the palette"),
    ("Close Other Panes", "Close other panes", "the palette"),
    ("Stop the Agent", "Stop the agent", "the palette"),
];

/// The submenus of choices in the View menu (b3181): each line of one is a way of picking what the submenu names, ticked while it is the one in force, so it is no command of its own
/// and `LONE` does not list it line by line (the lines of the colour schemes are as many as the picker has). The submenu is listed here with the palette row that is its door on Windows
/// (the other half of that row, or the picker it opens, does the other ways; Settings, Appearance has a row for each choice too) and the way in words. A new submenu is added here, and
/// the test of the lines below reads the rest.
const CHOICES: [(&str, &str, &str); 4] = [
    ("Color Scheme", "Change theme\u{2026}", "the palette's picker of looks, which lists every scheme"),
    ("Tabs", "Put the tabs at the bottom", "the palette (Put the tabs at the top, and the two about the tab list's side, are its other ways), and the row Tab position of Settings"),
    ("Pane Style", "Use compact pane heads", "the palette (Use comfortable pane heads is its other way), and the row of Settings"),
    ("Interface Style", "Change interface style\u{2026}", "the palette's page of the two styles, and the row of Settings"),
];

/// The labels of the lines of a list of menus, with the submenus read as well, but for the submenus of choices (`CHOICES`), whose lines are not commands of their own.
fn labels(items: &[OwnedMenuItem], lone: &mut Vec<String>) {
    for item in items {
        match item {
            OwnedMenuItem::Action { name, action, .. } => {
                if !ROWS.iter().any(|row| (row.make)().partial_eq(action.as_ref())) {
                    lone.push(name.clone());
                }
            }
            OwnedMenuItem::Submenu(menu) => {
                if !CHOICES.iter().any(|(name, _, _)| menu.name.as_ref() == *name) {
                    labels(&menu.items, lone)
                }
            }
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

#[gpui_kit::test]
fn each_submenu_of_choices_is_listed_with_its_door_on_windows_and_is_made_of_ways_to_pick(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        set_menus(cx);
    });
    let menus = cx.read(|cx| cx.get_menus()).expect("menus installed");
    let view = menus.iter().find(|menu| menu.name.as_ref() == "View").expect("the View menu");
    for (name, title, way) in CHOICES {
        let found = view.items.iter().find_map(|item| match item {
            OwnedMenuItem::Submenu(menu) if menu.name.as_ref() == name => Some(menu),
            _ => None,
        });
        let menu = found.unwrap_or_else(|| panic!("{name} is not a submenu of the View menu"));
        assert!(menu.items.len() >= 2, "{name}: a choice has two ways at least");
        assert!(menu.items.iter().all(|item| matches!(item, OwnedMenuItem::Action { .. })), "{name}: every line is a way to pick");
        assert!(way.split_whitespace().count() >= 2, "{name}: the way is said in words");
        assert_eq!(Command::ALL.iter().filter(|row| row.title() == title).count(), 1, "{name}: the palette has one row, `{title}`");
    }
    // A submenu that is not listed would have its lines counted as lone ones by the test above; one that is gone from the menu is taken out of the list.
    // MENDED to the new fact (b5152): a submenu whose every line has a row of the key table (Focus Pane, Resize Pane and Move Pane of the Shell menu) has no line that the test above
    // would count, and each of its lines has its key on Windows in the table, so it needs no entry here; one that has a line with no row still does.
    for menu in &menus {
        for item in &menu.items {
            if let OwnedMenuItem::Submenu(sub) = item {
                let keyed = sub.items.iter().all(|line| matches!(line, OwnedMenuItem::Action { action, .. } if ROWS.iter().any(|row| (row.make)().partial_eq(action.as_ref()))));
                assert!(CHOICES.iter().any(|(name, _, _)| sub.name.as_ref() == *name) || keyed, "{} > {}: a submenu that no list accounts for", menu.name, sub.name);
            }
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
    // The pane asks before it writes anything: nothing in its key handler sends a key, takes the press or leaves the handler before the question. What stands before it only writes down that the press came
    // (`taken_presses`, `text_keys`).
    let view = crate::testkit::tree::read("src/view.rs");
    let handler = &view[view.find("fn key_down_read").expect("the pane's key handler")..];
    let asks = handler.find("left_to_the_system(").expect("the question");
    let before: Vec<&str> = handler[..asks].lines().filter(|line| !line.trim_start().starts_with("//")).collect();
    for acts in ["input(", "input_typed(", "write(", "stop_propagation(", "emit(", "return"] {
        assert!(!before.iter().any(|line| line.contains(acts)), "the handler does `{acts}` before it asks the question: {before:?}");
    }
}

/// Close tab, the menu bar's line with Windows' own key (k8): Ctrl-F4 closes the tab of every Windows program that has tabs, beside Alt-Shift-W, the key that the PC's table has for it; Ctrl-W
/// is not it, for in a pane it is a shell's deletion of a word. The Mac's key is Option-Command-W alone.
#[test]
fn close_tab_has_control_f4_on_windows_beside_its_first_chord_and_control_w_is_the_shells() {
    use crate::keymap::table::row_of;
    use crate::keymap::windows::home_chords;
    assert_eq!(home_chords("close-tab"), ["alt-shift-w", "ctrl-f4"]);
    assert!(!home_chords("close-tab").contains(&"ctrl-w") && !home_chords("close-pane").contains(&"ctrl-w"), "Ctrl-W is the shell's");
    assert_eq!(row_of("close-tab").expect("a row").default_chords(), ["alt-cmd-w"], "a Mac: Option-Command-W alone (b3822)");
}
