//! `Import theme file...` of the palette (b5145; Rex Beta's `Import Theme File...`): the row asks the system's panel for ONE file, and what is chosen is read for its colours, kept as a look in the folder of looks and
//! worn, as the `Import...` button of the Appearance page does it (`settings_ui/theme_import.rs`); a file that is no theme says why and changes nothing, and a panel that is closed with no file changes nothing. A file that
//! says it is a Thread theme has no colours and is not read for them: the window hands it to the shell, which shows the sheet of the settings that the same file comes to from that page (`shell::thread_theme_door_tests`
//! follows it from there), and nothing is written or said here. The panel is GPUI's test platform's, which a test answers; the folder of looks is the test's own (`OwnList`). Nothing here pins a word of the window.

use super::palette_scene_tests::{Opened, find_command, open, press, window_says};
use super::*;
use crate::config::ThemeChoice;
use crate::palette::Command;
use crate::testkit::theme_files::{small_file, small_file_with, snapshot};
use crate::theme::custom::OwnList;
use crate::theme::schemes;
use gpui_kit::{Subscription, TestAppContext};
use std::cell::RefCell;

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

/// The Thread themes that the window hands on to the shell, as the paths it was given. The subscription is the caller's to keep for as long as the test listens.
fn hear_thread_themes(cx: &mut TestAppContext, o: &Opened) -> (Rc<RefCell<Vec<PathBuf>>>, Subscription) {
    let handed = Rc::new(RefCell::new(Vec::new()));
    let told = handed.clone();
    let listening = cx.update(|cx| {
        cx.subscribe(&o.view, move |_, event: &WorkspaceEvent, _| {
            if let WorkspaceEvent::ThreadThemeFile(path) = event {
                told.borrow_mut().push(path.clone());
            }
        })
    });
    (handed, listening)
}

/// The themes of VS Code that the window hands on to the shell to be looked at, as the colours that were read from them.
fn hear_reviews(cx: &mut TestAppContext, o: &Opened) -> (Rc<RefCell<Vec<crate::import::vscode::Reading>>>, Subscription) {
    let handed = Rc::new(RefCell::new(Vec::new()));
    let told = handed.clone();
    let listening = cx.update(|cx| {
        cx.subscribe(&o.view, move |_, event: &WorkspaceEvent, _| {
            if let WorkspaceEvent::ReviewLook(reading) = event {
                told.borrow_mut().push((**reading).clone());
            }
        })
    });
    (handed, listening)
}

/// A theme of VS Code as the marketplace has them: a comment, a comma before a bracket, and a key that a look has no place for.
pub(super) const MOONLIT: &str = r##"
// A dark theme of the VS Code kind.
{
    "name": "Moonlit",
    "type": "dark",
    "colors": {
        "editor.background": "#1f1f1f",
        "editor.foreground": "#cccccc",
        "terminal.ansiRed": "#f14c4c",
        "activityBar.background": "#181818",
    },
}
"##;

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
    let (handed, _listening) = hear_thread_themes(cx, &o);
    run_row(cx, &o);
    assert!(cx.did_prompt_for_paths());
    answer(cx, None);
    assert!(o.heard.borrow().is_empty(), "nothing is picked: {:?}", o.heard.borrow());
    assert_eq!(std::fs::read_dir(&looks).unwrap().count(), 0, "and nothing is written");
    assert!(handed.borrow().is_empty(), "and the settings are told of no file");
    assert_eq!(window_says(cx, &o), None, "and the window says nothing");
}

#[gpui_kit::test]
fn a_thread_theme_goes_to_the_settings_and_is_neither_read_for_colours_nor_kept_as_a_look(cx: &mut TestAppContext) {
    let (files, _looks, _own) = folders("palette-thread-theme");
    let o = open(cx, "");
    let (handed, _listening) = hear_thread_themes(cx, &o);
    let path = files.join("share.cursio-theme");
    std::fs::write(&path, small_file_with("left_out = [\"code\"]\n")).unwrap();
    let bytes = std::fs::read(&path).unwrap();
    let before = snapshot(&files);
    run_row(cx, &o);
    assert!(cx.did_prompt_for_paths(), "the same panel as for any theme file");
    answer(cx, Some(path.clone()));
    assert_eq!(*handed.borrow(), [path.clone()], "the settings are told of the file once: they show what it holds before anything is added");
    assert!(o.heard.borrow().is_empty(), "a Thread theme has no colours, so no look is picked: {:?}", o.heard.borrow());
    assert_eq!(window_says(cx, &o), None, "and the window has no complaint of colours that are not there");
    assert_eq!(snapshot(&files), before, "nothing is written, in the folder of looks or beside the file");
    assert_eq!(std::fs::read(&path).unwrap(), bytes, "and the file is as it was");
}

#[gpui_kit::test]
fn a_file_is_told_by_the_format_it_names_and_not_by_its_name_and_a_colour_file_is_still_worn(cx: &mut TestAppContext) {
    let (files, looks, _own) = folders("palette-thread-theme-claims");
    let o = open(cx, "");
    let (handed, _listening) = hear_thread_themes(cx, &o);
    let by_head = files.join("from-a-friend.toml");
    std::fs::write(&by_head, small_file()).unwrap();
    run_row(cx, &o);
    answer(cx, Some(by_head.clone()));
    assert_eq!(*handed.borrow(), [by_head], "a file that names the format at its start is a Thread theme whatever it is called");
    assert!(o.heard.borrow().is_empty());
    // The colour file after it goes the way that it always went.
    let nord_file = files.join("Nord");
    std::fs::write(&nord_file, nord()).unwrap();
    run_row(cx, &o);
    answer(cx, Some(nord_file));
    assert_eq!(*o.heard.borrow(), [Pick::Theme(ThemeChoice::Scheme("imported-ghostty-nord"))], "it is kept and picked, as it is when no Thread theme was asked for");
    assert!(looks.join("imported-ghostty-nord.toml").is_file());
    assert_eq!(handed.borrow().len(), 1, "and the settings are not told of it");
    assert!(window_says(cx, &o).is_some(), "the window says what it did");
}

#[gpui_kit::test]
fn a_thread_theme_that_will_not_be_taken_is_still_the_sheets_to_say_and_the_next_colour_file_is_worn(cx: &mut TestAppContext) {
    let (files, looks, _own) = folders("palette-thread-theme-refused");
    let o = open(cx, "");
    let (handed, _listening) = hear_thread_themes(cx, &o);
    // One that names code, one that is cut short and one that is no theme with the ending that a theme has: the sheet says why for each, so each is handed on whole.
    let mut sent = Vec::new();
    for (name, bytes) in [
        ("code.cursio-theme", small_file_with("kind = \"luau\"\n").into_bytes()),
        ("cut-short.cursio-theme", small_file().into_bytes()[..100].to_vec()),
        ("notes.cursio-theme", b"nothing to do with themes\n".to_vec()),
    ] {
        let path = files.join(name);
        std::fs::write(&path, bytes).unwrap();
        run_row(cx, &o);
        answer(cx, Some(path.clone()));
        sent.push(path);
    }
    assert_eq!(*handed.borrow(), sent, "each file that says it is a Thread theme goes to the sheet, which says why it is not taken");
    assert!(o.heard.borrow().is_empty(), "nothing is picked: {:?}", o.heard.borrow());
    assert_eq!(window_says(cx, &o), None, "the window does not say that there are no colours in a file that never had any");
    assert_eq!(std::fs::read_dir(&looks).unwrap().count(), 0, "and nothing is written");
    let good = files.join("Nord");
    std::fs::write(&good, nord()).unwrap();
    run_row(cx, &o);
    answer(cx, Some(good));
    assert_eq!(o.heard.borrow().len(), 1, "a good colour file after them is taken: {:?}", o.heard.borrow());
    assert_eq!(handed.borrow().len(), 3, "and it is not handed on");
}

#[gpui_kit::test]
fn a_file_that_is_gone_when_it_is_looked_at_is_said_by_the_window_and_handed_to_nobody(cx: &mut TestAppContext) {
    let (files, looks, _own) = folders("palette-thread-theme-gone");
    let o = open(cx, "");
    let (handed, _listening) = hear_thread_themes(cx, &o);
    let gone = files.join("gone.cursio-theme");
    run_row(cx, &o);
    answer(cx, Some(gone));
    assert!(handed.borrow().is_empty(), "a file that is not there is no Thread theme for the settings to look at: {:?}", handed.borrow());
    let line = window_says(cx, &o).expect("the window says why");
    assert!(line.contains("gone.cursio-theme"), "the line names the file: {line}");
    assert!(o.heard.borrow().is_empty(), "nothing is picked: {:?}", o.heard.borrow());
    assert_eq!(std::fs::read_dir(&looks).unwrap().count(), 0, "and nothing is written");
}

#[gpui_kit::test]
fn a_theme_of_vs_code_is_handed_on_to_be_looked_at_and_nothing_is_kept_picked_or_changed(cx: &mut TestAppContext) {
    let (files, _looks, _own) = folders("palette-vscode-theme");
    let o = open(cx, "");
    let (reviewed, _listening) = hear_reviews(cx, &o);
    let (handed, _also) = hear_thread_themes(cx, &o);
    let path = files.join("moonlit.json");
    std::fs::write(&path, MOONLIT).unwrap();
    let bytes = std::fs::read(&path).unwrap();
    let before = snapshot(&files);
    run_row(cx, &o);
    answer(cx, Some(path.clone()));
    // The colours are what the reader that the settings' `Import theme` uses makes of the same file, so the two doors show the same.
    let Ok(crate::import::theme_file::Chosen::Review(expected)) = crate::import::theme_file::choose(&path) else { panic!("the file is a theme of VS Code") };
    assert_eq!(*reviewed.borrow(), [expected], "the colours of the file are handed on to be looked at, once");
    assert!(handed.borrow().is_empty(), "it is no Thread theme");
    assert!(o.heard.borrow().is_empty(), "nothing is picked: the sheet that shows the colours keeps them when the person says so: {:?}", o.heard.borrow());
    assert_eq!(window_says(cx, &o), None, "and the window has nothing to say yet");
    assert_eq!(snapshot(&files), before, "nothing is written, in the folder of looks or beside the file");
    assert_eq!(std::fs::read(&path).unwrap(), bytes, "and the file is as it was");
}

#[gpui_kit::test]
fn a_theme_of_vs_code_that_cannot_be_read_says_why_and_changes_nothing_and_a_good_file_after_it_is_taken(cx: &mut TestAppContext) {
    let (files, looks, _own) = folders("palette-vscode-broken");
    let o = open(cx, "");
    let (reviewed, _listening) = hear_reviews(cx, &o);
    // A file that begins as a theme of VS Code does and is cut short is read as one, and says that it is not valid.
    let cut = files.join("cut.json");
    std::fs::write(&cut, "// a theme\n{ \"name\": \"Cut\", \"colors\": { \"editor.background\": ").unwrap();
    run_row(cx, &o);
    answer(cx, Some(cut));
    assert!(reviewed.borrow().is_empty(), "nothing is handed on to be looked at");
    assert!(o.heard.borrow().is_empty(), "nothing is picked: {:?}", o.heard.borrow());
    assert_eq!(std::fs::read_dir(&looks).unwrap().count(), 0, "and nothing is written");
    let line = window_says(cx, &o).expect("the window says why");
    assert!(line.contains("cut.json"), "the line names the file: {line}");
    let good = files.join("Nord");
    std::fs::write(&good, nord()).unwrap();
    run_row(cx, &o);
    answer(cx, Some(good));
    assert_eq!(o.heard.borrow().len(), 1, "a good file after it is taken: {:?}", o.heard.borrow());
    assert!(reviewed.borrow().is_empty(), "and it is not handed on");
}
