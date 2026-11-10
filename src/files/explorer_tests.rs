//! What Explorer is asked to do with a path on Windows (`build202_win_left_after_build199`, x3): the Windows shape of the one rule that every door passes (`open_arguments_as`).
//! A file is shown selected in its folder and never handed to Explorer alone, which would run it; a folder is opened; and the ways that open a file start a program (build228 t7): what
//! Windows would run when it opens it is shown in Notepad as text, and the rest is Explorer's, or the program that was named.
//! The Mac's shape is `open_guard_tests`'s, and it is the one that a test of the window reads on every system.

use super::*;
use crate::testkit::scratch::Scratch;

/// What Explorer would be given, as words.
fn words(path: &Path, how: Open) -> Vec<String> {
    open_arguments_as(true, path, how).iter().map(|part| part.to_string_lossy().into_owned()).collect()
}

/// The path as text with `\` between the names, which is what Explorer is given of the place of a test (`C:\...` where it runs on Windows).
fn spelled(path: &Path) -> String {
    path.display().to_string().replace('/', "\\")
}

#[test]
fn a_file_is_shown_selected_in_its_folder_and_is_never_given_to_explorer_by_itself() {
    let scratch = Scratch::new("explorer-files");
    let dir = scratch.create();
    // The kinds that Windows runs when they are opened, and names that have a space, a comma and a bracket in them: each is one name after `/select,`.
    for name in ["tool.exe", "setup.bat", "go.cmd", "link.lnk", "run.ps1", "a.vbs", "my notes.txt", "one, two.txt", "(1) [copy].md"] {
        let path = dir.join(name);
        std::fs::write(&path, "x\n").unwrap();
        assert_eq!(words(&path, Open::Show), vec!["/select,".to_string(), spelled(&path)], "{name}: shown, selected, and not run");
    }
}

#[test]
fn a_file_that_is_gone_is_still_only_selected_never_opened() {
    let scratch = Scratch::new("explorer-gone");
    let gone = scratch.create().join("gone.exe");
    assert_eq!(words(&gone, Open::Show), vec!["/select,".to_string(), spelled(&gone)], "what is not there cannot be told for a folder, so it is not opened");
}

#[test]
fn a_folder_is_opened_whatever_its_name_says() {
    let scratch = Scratch::new("explorer-folders");
    let dir = scratch.create();
    for name in ["src", "docs.d", "my app", "tool.exe", "flow.cmd"] {
        let folder = dir.join(name);
        std::fs::create_dir(&folder).unwrap();
        assert_eq!(words(&folder, Open::Show), vec![spelled(&folder)], "{name}: a folder is opened in Explorer");
    }
}

#[test]
fn the_ways_that_open_a_file_show_what_runs_as_text_and_leave_the_rest_to_what_windows_has_for_it() {
    // Mended to the new fact (build228 t7): the ways that open a file start a program on Windows, and none of them runs the file.
    let scratch = Scratch::new("explorer-opens");
    let dir = scratch.create();
    let program = |path: &Path, how: Open| windows_door(path, how).0;
    // A kind that Windows runs when it opens it: Notepad shows it, whichever way it was asked, and Explorer is never given it by itself.
    for name in ["setup.exe", "go.bat", "run.ps1", "link.lnk", "SETUP.EXE", "a.vbs", "setup.exe."] {
        let path = dir.join(name);
        std::fs::write(&path, "x\n").unwrap();
        for how in [Open::Default, Open::Text] {
            assert_eq!(program(&path, how), WindowsProgram::Notepad, "{name} {how:?}: shown as text, not run");
            assert_eq!(words(&path, how), vec![spelled(&path)], "{name} {how:?}");
        }
    }
    // A document: Explorer opens it by what Windows has for its kind; as text it is Notepad's; with a program that was named, that program's.
    let note = dir.join("notes.md");
    std::fs::write(&note, "x\n").unwrap();
    assert_eq!((program(&note, Open::Default), words(&note, Open::Default)), (WindowsProgram::Explorer, vec![spelled(&note)]));
    assert_eq!((program(&note, Open::Text), words(&note, Open::Text)), (WindowsProgram::Notepad, vec![spelled(&note)]));
    assert_eq!((program(&note, Open::With("zed")), words(&note, Open::With("zed"))), (WindowsProgram::Named("zed"), vec![spelled(&note)]));
    // A folder is opened in Explorer, whatever its name says and whichever way it is asked: Notepad is never given one.
    for name in ["src", "tool.exe"] {
        let folder = dir.join(name);
        std::fs::create_dir(&folder).unwrap();
        for how in [Open::Default, Open::Text] {
            assert_eq!((program(&folder, how), words(&folder, how)), (WindowsProgram::Explorer, vec![spelled(&folder)]), "{name} {how:?}");
        }
    }
}

#[test]
fn a_path_is_spelled_as_explorer_takes_it() {
    for (given, taken) in [
        (r"C:\Users\me\My Files\a.txt", r"C:\Users\me\My Files\a.txt"),
        (r"C:/Users/me/a.txt", r"C:\Users\me\a.txt"),
        (r"C:\Users/me\docs/a.txt", r"C:\Users\me\docs\a.txt"),
        (r"\\?\C:\Users\me\a.txt", r"C:\Users\me\a.txt"),
        (r"\\?\UNC\host\share\a.txt", r"\\host\share\a.txt"),
        (r"\\host\share\a.txt", r"\\host\share\a.txt"),
    ] {
        assert_eq!(explorer_spelling(Path::new(given)), std::ffi::OsString::from(taken), "{given}");
    }
}

#[test]
fn the_mac_s_shape_of_the_arguments_is_what_it_was_and_is_the_one_a_test_reads() {
    let scratch = Scratch::new("explorer-mac");
    let dir = scratch.create();
    let path = dir.join("go.tool");
    std::fs::write(&path, "x\n").unwrap();
    for how in [Open::Show, Open::Default, Open::Text, Open::With("Zed")] {
        assert_eq!(open_arguments_as(false, &path, how), open_arguments(&path, how), "{how:?}");
    }
    assert!(!crate::os_words::windows_words(), "the window of a test reads the Mac's words and keys on every system");
}

/// `open` goes through the same arguments and an offscreen build records them: in a test of the window they are the Mac's, whatever system it runs on.
#[cfg(feature = "offscreen")]
#[test]
fn open_records_the_macs_line_in_a_test_of_the_window() {
    let scratch = Scratch::new("explorer-recorded");
    let path = scratch.create().join("note.md");
    std::fs::write(&path, "x\n").unwrap();
    open(&path, Open::Show);
    assert!(opened().contains(&format!("-R {}", path.display())), "{:?}", opened());
}
