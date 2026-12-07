//! `Import theme file...` of the palette (b5145; Rex Beta's `Import Theme File...`): the row asks the system's panel for ONE file, and what is chosen is read for its colours, kept as a look in the folder of looks and
//! worn, as the `Import...` button of the Appearance page does it (`settings_ui/theme_import.rs`); a file that is no theme says why and changes nothing, and a panel that is closed with no file changes nothing. The panel
//! is GPUI's test platform's, which a test answers; the folder of looks is the test's own (`OwnList`). Nothing here pins a word of the window.

use super::palette_scene_tests::{Opened, find_command, open, press, window_says};
use super::*;
use crate::config::ThemeChoice;
use crate::palette::Command;
use crate::theme::custom::OwnList;
use crate::theme::schemes;
use gpui_kit::TestAppContext;

/// A Ghostty theme with the sixteen colours of the palette and the three of the text.
fn nord() -> String {
    let mut text = String::new();
    for (at, shade) in ["3b4252", "bf616a", "a3be8c", "ebcb8b", "81a1c1", "b48ead", "88c0d0", "e5e9f0", "4c566a", "bf616a", "a3be8c", "ebcb8b", "81a1c1", "b48ead", "8fbcbb", "eceff4"]
        .into_iter()
        .enumerate()
    {
        text.push_str(&format!("palette = {at}=#{shade}\n"));
    }
    text.push_str("background = #2e3440\nforeground = #d8dee9\ncursor-color = #d8dee9\n");
    text
}

/// A folder of looks of this test's own, empty, that the window reads and writes in place of the Mac's, and a folder beside it for the files that a person has.
fn folders(name: &str) -> (PathBuf, PathBuf, OwnList) {
    let files = crate::testkit::import::tests_folder(name);
    let looks = files.join("looks");
    std::fs::create_dir_all(&looks).unwrap();
    let own = OwnList::begin();
    assert!(own.reload(&looks).is_empty(), "an empty folder has no mistake");
    (files, looks, own)
}

/// The row, run as the palette runs the one that is picked: the system's panel is asked for.
fn run_row(cx: &mut TestAppContext, o: &Opened) {
    find_command(cx, o, Command::ImportThemeFile);
    press(cx, o, "enter");
}

/// What the panel that was asked for answers: the one file, or none.
fn answer(cx: &mut TestAppContext, chosen: Option<PathBuf>) {
    cx.simulate_path_prompt_response(move |options| {
        assert!(options.files && !options.directories && !options.multiple, "one file, and no folder: {options:?}");
        chosen.map(|path| vec![path])
    });
    cx.run_until_parked();
}

#[gpui_kit::test]
fn the_row_asks_for_one_file_and_what_is_chosen_is_kept_as_a_look_and_picked(cx: &mut TestAppContext) {
    let (files, looks, _own) = folders("palette-theme-file");
    let o = open(cx, "");
    let path = files.join("Nord");
    std::fs::write(&path, nord()).unwrap();
    assert!(!cx.did_prompt_for_paths());
    run_row(cx, &o);
    assert!(cx.did_prompt_for_paths(), "the system's own panel is asked, and not the dialog of a whole other terminal");
    answer(cx, Some(path));
    assert_eq!(*o.heard.borrow(), [Pick::Theme(ThemeChoice::Scheme("imported-ghostty-nord"))], "the look is picked as one from the list of looks is");
    assert!(looks.join("imported-ghostty-nord.toml").is_file(), "and it is a file of the folder of looks");
    assert_eq!(schemes::find("imported-ghostty-nord").map(|look| look.name), Some("Nord"), "the list of looks has it already, not when the folder is heard");
    assert!(window_says(cx, &o).is_some(), "the window says what it did");
}

#[gpui_kit::test]
fn a_file_that_is_no_theme_says_why_and_changes_nothing_and_a_good_one_after_it_is_taken(cx: &mut TestAppContext) {
    let (files, looks, _own) = folders("palette-theme-refused");
    let o = open(cx, "");
    let notes = files.join("notes.txt");
    std::fs::write(&notes, "nothing to do with colours\n").unwrap();
    run_row(cx, &o);
    answer(cx, Some(notes));
    assert!(o.heard.borrow().is_empty(), "nothing is picked: {:?}", o.heard.borrow());
    assert_eq!(std::fs::read_dir(&looks).unwrap().count(), 0, "and nothing is written");
    let line = window_says(cx, &o).expect("the window says why");
    assert!(line.contains("notes.txt"), "the line names the file: {line}");
    let good = files.join("Nord");
    std::fs::write(&good, nord()).unwrap();
    run_row(cx, &o);
    answer(cx, Some(good));
    assert_eq!(o.heard.borrow().len(), 1, "a good file after it is taken: {:?}", o.heard.borrow());
}

#[gpui_kit::test]
fn a_panel_that_is_closed_with_no_file_changes_nothing(cx: &mut TestAppContext) {
    let (_files, looks, _own) = folders("palette-theme-cancel");
    let o = open(cx, "");
    run_row(cx, &o);
    assert!(cx.did_prompt_for_paths());
    answer(cx, None);
    assert!(o.heard.borrow().is_empty(), "nothing is picked: {:?}", o.heard.borrow());
    assert_eq!(std::fs::read_dir(&looks).unwrap().count(), 0, "and nothing is written");
}
