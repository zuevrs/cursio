//! The room round the text of a pane in what comes from Ghostty: its `window-padding-x` and `window-padding-y` are the two numbers that Cursio has, the room at the sides and the room under
//! the last row (`terminal.padding_x` and `terminal.padding_y`, Settings, Terminal, Display). They are carried as they stand, in points, and neither is counted as a setting that Cursio has
//! no place for. WezTerm's `window_padding` and the `padding` of a Windows Terminal profile are read as the pair of Ghostty's is, each side of an axis being a number of its own.

use super::*;

fn ghostty(text: &str) -> Imported {
    ghostty::parse(text, &|_| None)
}

/// A WezTerm file of the lines given, as a person writes one.
fn wezterm_with(lines: &str) -> Imported {
    wezterm::parse(&format!("local wezterm = require 'wezterm'\nlocal config = wezterm.config_builder()\n{lines}\nreturn config\n"))
}

/// A Windows Terminal file whose profiles have in common the `padding` given, as JSON.
fn windows_terminal_with(padding: &str) -> Imported {
    windows_terminal::parse(&format!("{{ \"profiles\": {{ \"defaults\": {{ \"padding\": {padding} }}, \"list\": [] }} }}")).finish()
}

fn what(imported: &Imported) -> Vec<&str> {
    imported.skipped.iter().map(|one| one.what.as_str()).collect()
}

#[test]
fn the_two_paddings_of_ghostty_come_as_the_two_numbers_of_the_room_and_neither_is_counted_as_another_setting() {
    let imported = ghostty("window-padding-x = 8\nwindow-padding-y = 6\nshell-integration = zsh\n");
    // What Cursio has no place for is the shell integration alone: the two paddings are not in the count, and not in the words that name the settings.
    let left: Vec<&str> = imported.skipped.iter().map(|one| one.what.as_str()).collect();
    // Mended to the new fact: one setting is `1 other setting`, and no longer `1 other settings`.
    assert_eq!(left, ["1 other setting"], "{:?}", imported.skipped);
    assert!(imported.skipped[0].why.contains("shell-integration") && !imported.skipped[0].why.contains("padding"), "{:?}", imported.skipped);
    assert!(!imported.is_empty(), "a room is something that came");

    // The numbers are written with the picks of the Settings window and the config reads them back: the file keeps its two numbers, and what it had stays.
    let dir = tests_folder("padding-apply");
    let config = dir.join("config.toml");
    std::fs::write(&config, "# my settings\ntheme = \"light\"\n\n[terminal]\nscrollback = 7000\n").unwrap();
    apply_in(&config, &dir.join("data"), &imported, 1_791_900_000).unwrap();
    let after = std::fs::read_to_string(&config).unwrap();
    let parsed = crate::config::Config::parse(&after).unwrap();
    assert_eq!((parsed.terminal.padding_x, parsed.terminal.padding_y), (Some(8.0), Some(6.0)), "{after}");
    assert!(after.starts_with("# my settings\n") && after.contains("scrollback = 7000"), "{after}");
}

#[test]
fn a_pair_of_one_number_twice_is_that_number_and_a_pair_that_differs_or_a_word_that_is_no_number_is_skipped_with_its_reason() {
    let twice = ghostty("window-padding-x = 12,12\nwindow-padding-y = 3\n");
    assert_eq!((twice.padding_x, twice.padding_y), (Some(12.0), Some(3.0)));
    assert!(twice.skipped.is_empty(), "{:?}", twice.skipped);
    assert_eq!(twice.comes(), [("Horizontal padding", "12 pt".to_string()), ("Vertical padding", "3 pt".to_string())]);
    // Cursio has one number for each of the two rooms: a pair that says two, and a value that is no number, do not come and are said as skipped.
    let apart = ghostty("window-padding-x = 2,4\nwindow-padding-y = banana\n");
    assert_eq!((apart.padding_x, apart.padding_y), (None, None));
    let left: Vec<&str> = apart.skipped.iter().map(|one| one.what.as_str()).collect();
    assert_eq!(left, ["window-padding-x (2,4)", "window-padding-y (banana)"], "{:?}", apart.skipped);
    assert!(apart.is_empty() && plan(&apart).changes.is_empty(), "nothing came, so nothing is written");
    // Held to the room that Cursio takes, with a note; an empty value is Ghostty's own room again and says nothing.
    let wide = ghostty("window-padding-x = 100\nwindow-padding-y = \n");
    assert_eq!((wide.padding_x, wide.padding_y), (Some(48.0), None));
    assert!(wide.notes.iter().any(|note| note.contains("100") && note.contains("48")), "{:?}", wide.notes);
    assert!(wide.skipped.is_empty(), "{:?}", wide.skipped);
}

#[test]
fn the_window_padding_of_wezterm_comes_as_the_two_numbers_of_the_room_and_is_not_counted_as_another_setting() {
    let imported = wezterm_with("config.window_padding = { left = 4, right = 4, top = 2, bottom = 2 }\nconfig.enable_tab_bar = false");
    assert_eq!((imported.padding_x, imported.padding_y), (Some(4.0), Some(2.0)));
    // What Cursio has no place for is the tab bar alone: the padding is not in the count, and not in the words that name the settings.
    // Mended to the new fact: one setting is `1 other setting`, and no longer `1 other settings`.
    assert_eq!(what(&imported), ["1 other setting"], "{:?}", imported.skipped);
    assert!(imported.skipped[0].why.contains("enable_tab_bar") && !imported.skipped[0].why.contains("window_padding"), "{:?}", imported.skipped);
    assert_eq!(imported.comes(), [("Horizontal padding", "4 pt".to_string()), ("Vertical padding", "2 pt".to_string())]);
    // An axis of which the table says no side says nothing, and a side that it leaves out is WezTerm's own nothing: the two sides of a pair must still be one number.
    let sides = wezterm_with("config.window_padding = { left = 4, right = 4 }");
    assert_eq!((sides.padding_x, sides.padding_y), (Some(4.0), None));
    assert!(sides.skipped.is_empty(), "{:?}", sides.skipped);
    let lopsided = wezterm_with("config.window_padding = { left = 4 }");
    assert_eq!((lopsided.padding_x, lopsided.padding_y), (None, None));
    assert_eq!(what(&lopsided), ["window_padding at the sides (4,0)"], "{:?}", lopsided.skipped);
    // The file is written to the settings as Ghostty's is: the two numbers, and what was there stays.
    let dir = tests_folder("wezterm-padding-apply");
    let config = dir.join("config.toml");
    std::fs::write(&config, "[terminal]\nscrollback = 7000\n").unwrap();
    apply_in(&config, &dir.join("data"), &imported, 1_791_900_000).unwrap();
    let after = std::fs::read_to_string(&config).unwrap();
    let parsed = crate::config::Config::parse(&after).unwrap();
    assert_eq!((parsed.terminal.padding_x, parsed.terminal.padding_y), (Some(4.0), Some(2.0)), "{after}");
}

#[test]
fn a_window_padding_of_wezterm_that_has_no_twin_is_skipped_with_its_reason_and_one_outside_what_cursio_takes_is_held_to_it() {
    // Sides that differ, and a word with a unit (`1cell` is the size of the font's cell, which is no number of points): each axis is skipped by its own name, and nothing is written.
    let apart = wezterm_with("config.window_padding = { left = 2, right = 6, top = '1cell', bottom = 2 }");
    assert_eq!((apart.padding_x, apart.padding_y), (None, None));
    assert_eq!(what(&apart), ["window_padding at the sides (2,6)", "window_padding above and below (1cell,2)"], "{:?}", apart.skipped);
    assert!(apart.is_empty() && plan(&apart).changes.is_empty(), "nothing came, so nothing is written");
    // What is worked out in Lua is not run: the table is left, and said so, as the other settings that Cursio reads are.
    let computed = wezterm_with("config.window_padding = wezterm.padding()");
    assert!(computed.padding_x.is_none() && computed.padding_y.is_none() && what(&computed).iter().any(|word| word.contains("window_padding")), "{:?}", computed.skipped);
    let wide = wezterm_with("config.window_padding = { left = 100, right = 100, top = 0, bottom = 0 }");
    assert_eq!((wide.padding_x, wide.padding_y), (Some(48.0), Some(0.0)));
    assert!(wide.notes.iter().any(|note| note.contains("100") && note.contains("48")), "{:?}", wide.notes);
    assert!(wide.skipped.is_empty(), "{:?}", wide.skipped);
}

#[test]
fn the_padding_of_a_windows_terminal_profile_comes_as_the_two_numbers_of_the_room_and_is_not_dropped_without_a_word() {
    // One number is the room on all four sides, two are the sides and then the top and the bottom, four are left, top, right and bottom.
    for (padding, room) in [("\"8\"", (8.0, 8.0)), ("\"8, 4\"", (8.0, 4.0)), ("\"6, 2, 6, 2\"", (6.0, 2.0)), ("8", (8.0, 8.0))] {
        let imported = windows_terminal_with(padding);
        assert_eq!((imported.padding_x, imported.padding_y), (Some(room.0), Some(room.1)), "{padding}");
        assert!(imported.skipped.is_empty(), "{padding}: {:?}", imported.skipped);
        assert_eq!(imported.comes(), [("Horizontal padding", format!("{} pt", room.0)), ("Vertical padding", format!("{} pt", room.1))], "{padding}");
    }
    // A profile's own is over what all of them have, as every other key of a profile is.
    let own = windows_terminal::parse(
        "{ \"defaultProfile\": \"{aa}\", \"profiles\": { \"defaults\": { \"padding\": \"8\" }, \"list\": [ { \"guid\": \"{aa}\", \"name\": \"A\", \"padding\": \"3, 1\" } ] } }",
    )
    .finish();
    assert_eq!((own.padding_x, own.padding_y), (Some(3.0), Some(1.0)));
    // Cursio has one number for each of the two rooms: sides that differ, and what is no number or no count of them, are skipped by name with their reason.
    let apart = windows_terminal_with("\"1, 2, 3, 4\"");
    assert_eq!((apart.padding_x, apart.padding_y), (None, None));
    assert_eq!(what(&apart), ["padding at the sides (1,3)", "padding above and below (2,4)"], "{:?}", apart.skipped);
    let odd = windows_terminal_with("\"1, 2, 3\"");
    assert_eq!((odd.padding_x, odd.padding_y), (None, None));
    assert_eq!(what(&odd), ["padding (1, 2, 3)"], "{:?}", odd.skipped);
    let word = windows_terminal_with("\"wide\"");
    assert_eq!(what(&word), ["padding at the sides (wide)", "padding above and below (wide)"], "{:?}", word.skipped);
    assert!(word.is_empty(), "nothing came");
    // Held to the room that Cursio takes, with a note.
    let wide = windows_terminal_with("\"100\"");
    assert_eq!((wide.padding_x, wide.padding_y), (Some(48.0), Some(48.0)));
    assert!(wide.notes.iter().any(|note| note.contains("100") && note.contains("48")), "{:?}", wide.notes);
}
