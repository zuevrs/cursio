//! The words of the row that holds the scene behind the Threads (A1145, his "scenes only work on the start screen"): the row is `Thread background` and its one sentence names the scene behind the
//! whole Thread (the window's word for a conversation), because a scene no longer goes with the first message; and the plugin that comes with the app no longer says that its scenes are for the empty Thread. The old title still finds the row in
//! the search, since a person who knew it by that name looks for it by that name.

use super::*;

/// The lines of the table of doors, which names every row of a page by its title (`rows.tsv`).
const DOORS: &str = include_str!("../rows.tsv");

/// The manifest of the plugin that comes with the app (its description is what Settings, Plugins says of it).
const GROUNDS: &str = include_str!("../../../plugins/open-scenes/plugin.toml");

#[test]
fn the_sentence_of_the_row_names_the_scene_behind_the_whole_thread_in_the_pages_one_line() {
    let about = terminal_page::THREAD_BACKGROUND_ABOUT;
    for word in ["scene", "whole Thread"] {
        assert!(about.contains(word), "the sentence names the {word}: {about:?}");
    }
    assert!(!about.contains("first message"), "no word says that the background goes with the first message, since a scene stays: {about:?}");
    assert!(!about.ends_with('.') && about.chars().count() <= 72, "the page's one sentence, no full stop and no more than 72 letters: {about:?}");
}

#[test]
fn the_row_is_found_by_its_new_title_and_by_the_old_one_and_by_the_scene_and_the_conversation() {
    let words = terminal_page::THREAD_BACKGROUND_WORDS;
    for query in ["thread background", "empty thread background", "scene", "scenes", "conversation", "glyphs", "plain", "wallpaper"] {
        assert!(words.contains(query), "{query:?} finds the row: {words}");
    }
}

#[test]
fn the_table_of_doors_names_the_row_thread_background_and_no_row_empty_thread_background() {
    let rows: Vec<&str> = DOORS.lines().filter(|line| !line.starts_with('#')).collect();
    // Mended to the new fact (the page in the calm shape): the row is one that a person sets once, so its door names the fold that it stands behind. Mended again (fewer rows): the folds of the page
    // have names of their own now (`appearance_folds.rs`), and this row is in the one of the window.
    assert!(rows.contains(&"appearance\tappearance-window\tThread background"), "the door is the row's new title: {rows:?}");
    assert!(!rows.iter().any(|line| line.ends_with("Empty Thread background")), "and the old title is no door");
}

#[test]
fn the_plugin_that_comes_with_the_app_does_not_say_that_its_scenes_are_for_the_empty_thread() {
    let line = GROUNDS.lines().find(|line| line.starts_with("description")).expect("the manifest has a description");
    assert!(!line.to_lowercase().contains("empty thread"), "its scenes stand behind the conversation too: {line}");
    assert!(line.contains("scenes") && line.contains("Thread"), "it says what it gives and where: {line}");
}
