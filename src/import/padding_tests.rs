//! The room round the text of a pane in what comes from Ghostty: its `window-padding-x` and `window-padding-y` are the two numbers that Cursio has, the room at the sides and the room under
//! the last row (`terminal.padding_x` and `terminal.padding_y`, Settings, Terminal, Display). They are carried as they stand, in points, and neither is counted as a setting that Cursio has
//! no place for.

use super::*;

fn ghostty(text: &str) -> Imported {
    ghostty::parse(text, &|_| None)
}

#[test]
fn the_two_paddings_of_ghostty_come_as_the_two_numbers_of_the_room_and_neither_is_counted_as_another_setting() {
    let imported = ghostty("window-padding-x = 8\nwindow-padding-y = 6\nshell-integration = zsh\n");
    // What Cursio has no place for is the shell integration alone: the two paddings are not in the count, and not in the words that name the settings.
    let left: Vec<&str> = imported.skipped.iter().map(|one| one.what.as_str()).collect();
    assert_eq!(left, ["1 other settings"], "{:?}", imported.skipped);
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
