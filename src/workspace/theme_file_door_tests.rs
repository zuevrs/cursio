//! `Import theme file...` of the palette, followed from the row to what the person sees, through the real shell and with the settings shut to start with, as a person finds them: a file that says it is a
//! Thread theme brings the settings forward on Appearance with the sheet that says what it holds, and a theme of VS Code opens the sheet over the window that shows its colours. Neither keeps a look or writes
//! a file, and the file that was chosen is as it was. The halves are tried where they are (`theme_file_import_tests` for what the window hands on, `shell::thread_theme_door_tests` and
//! `shell::theme_editor_tests` for what the shell does with it); this is the one file from the row to the end. The shell is GPUI's test platform over a session that is closed, and the panel is the
//! platform's, which a test answers.

use super::settings_toggle_tests::{Opened, opened, settings_open, settle};
use super::theme_file_import_tests::MOONLIT;
use crate::palette::Command;
use crate::testkit::theme_files::{small_file_with, snapshot};
use crate::theme::custom::OwnList;
use gpui_kit::TestAppContext;
use std::path::PathBuf;

/// A folder for the files that a person has, with the folder of looks inside it and the list of looks that the window reads and writes in place of the Mac's.
fn folders(name: &str) -> (PathBuf, OwnList) {
    let files = crate::testkit::import::tests_folder(name);
    let looks = files.join("looks");
    std::fs::create_dir_all(&looks).unwrap();
    let own = OwnList::begin();
    assert!(own.reload(&looks).is_empty(), "an empty folder has no mistake");
    (files, own)
}

/// The row, run as the palette runs the one that is picked, and the one file that the system's panel answers with.
fn give_the_row(cx: &mut TestAppContext, o: &Opened, path: PathBuf) {
    let local = o.shell.read_with(cx, |shell, _| shell.local());
    o.handle.update(cx, |_, window, cx| local.update(cx, |workspace, cx| workspace.run_command(Command::ImportThemeFile, window, cx))).expect("the window is open");
    cx.simulate_path_prompt_response(move |options| {
        assert!(options.files && !options.directories && !options.multiple, "one file, and no folder: {options:?}");
        Some(vec![path])
    });
    settle(cx, o);
}

/// What the open settings say of themselves, as a script reads it.
fn settings_said(cx: &mut TestAppContext, o: &Opened) -> String {
    o.shell.read_with(cx, |shell, cx| shell.settings_view().map(|view| view.read(cx).describe(cx)).unwrap_or_default())
}

/// Whether the sheet that shows the colours of a theme of VS Code is open over the window.
fn colours_sheet_open(cx: &mut TestAppContext, o: &Opened) -> bool {
    o.shell.read_with(cx, |shell, _| shell.theme_editor_view().is_some())
}

#[gpui_kit::test]
fn a_thread_theme_given_to_the_row_opens_the_settings_on_appearance_with_the_sheet_and_writes_nothing(cx: &mut TestAppContext) {
    let (files, _own) = folders("palette-door-thread-theme");
    let o = opened(cx);
    let path = files.join("share.cursio-theme");
    std::fs::write(&path, small_file_with("left_out = [\"code\"]\n")).unwrap();
    let bytes = std::fs::read(&path).unwrap();
    let before = snapshot(&files);
    assert!(!settings_open(cx, &o), "the settings are shut when the row is run");
    give_the_row(cx, &o, path.clone());
    assert!(settings_open(cx, &o), "the file brought the settings forward");
    let seen = settings_said(cx, &o);
    assert!(seen.contains("page: appearance"), "the sheet is over the page that the Thread's scenes belong to: {seen}");
    assert!(seen.contains("thread theme sheet: asking; file share.cursio-theme"), "the sheet asks, and names the file: {seen}");
    assert!(!colours_sheet_open(cx, &o), "a Thread theme has no colours to look at");
    assert_eq!(snapshot(&files), before, "nothing is written, in the folder of looks or beside the file");
    assert_eq!(std::fs::read(&path).unwrap(), bytes, "and the file is as it was");
}

#[gpui_kit::test]
fn a_theme_of_vs_code_given_to_the_row_opens_the_sheet_over_the_window_and_keeps_nothing(cx: &mut TestAppContext) {
    let (files, _own) = folders("palette-door-vscode");
    let o = opened(cx);
    let path = files.join("moonlit.json");
    std::fs::write(&path, MOONLIT).unwrap();
    let bytes = std::fs::read(&path).unwrap();
    let before = snapshot(&files);
    assert!(!colours_sheet_open(cx, &o), "no sheet when the row is run");
    give_the_row(cx, &o, path.clone());
    assert!(colours_sheet_open(cx, &o), "the colours of the file are in the sheet over the window");
    assert!(!settings_open(cx, &o), "and the settings were not opened for a file that is no Thread theme");
    assert_eq!(snapshot(&files), before, "nothing is kept as a look until the person saves it in the sheet, and nothing is written beside the file");
    assert_eq!(std::fs::read(&path).unwrap(), bytes, "and the file is as it was");
}
