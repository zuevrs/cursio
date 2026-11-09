//! What Explorer is asked to do with a path on Windows (`build202_win_left_after_build199`, x3): the Windows shape of the one rule that every door passes (`open_arguments_as`).
//! A file is shown selected in its folder and never handed to Explorer alone, which would run it; a folder is opened; and the ways that would open a file start nothing there yet.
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
fn the_ways_that_would_open_a_file_start_nothing_on_windows_yet() {
    let scratch = Scratch::new("explorer-opens");
    let path = scratch.create().join("setup.exe");
    std::fs::write(&path, "x\n").unwrap();
    for how in [Open::Default, Open::Text, Open::With("Zed")] {
        assert!(open_arguments_as(true, &path, how).is_empty(), "{how:?}: no program is asked to open a file, so a file is never run");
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
