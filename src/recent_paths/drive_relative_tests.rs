//! A name that has a drive and no root (`C:notes.txt`, `D:..\x.txt`) is a place in the folder that the drive keeps for the program that asks, which a line does not say and the list cannot know: it is no whole path, it is not
//! listed, and the disk is not asked about it (asked, it would answer for the folder of this program on that drive, and the row would name a file of another folder). A name with a root and no drive (`\notes\a.md`) is on
//! the drive of the folder that the command was run in, and a name with both is whole.

use super::*;
use std::cell::RefCell;

/// What the list holds, and what the disk was asked about, for a line run in `folder` when everything that is asked about is there.
fn made_of(folder: &str, line: &str) -> (Vec<String>, Vec<String>) {
    let runs = [Run { at: 1, folder: folder.to_string(), line: line.to_string(), exit: Some(0) }];
    let asked = RefCell::new(Vec::new());
    let exists = |path: &Path| {
        asked.borrow_mut().push(path.display().to_string());
        true
    };
    let found = recent(&Sources { panes: &[], runs: &runs, home: None }, &exists);
    (found.iter().map(|path| path.display().to_string()).collect(), asked.into_inner())
}

#[cfg(windows)]
#[test]
fn a_name_with_a_drive_and_no_root_is_no_whole_path_and_the_disk_is_not_asked_about_it() {
    let line = r#"type C:notes.txt c:sub\a.md D:..\x.txt "C:my docs\b.txt" C:..\..\y.txt C:~\z.txt C:foo/bar.rs"#;
    let (found, asked) = made_of(r"C:\work", line);
    assert_eq!(found, [r"C:\work"], "only the folder that the line was run in: no name of the line has a root");
    assert_eq!(asked, [r"C:\work"], "and the disk was asked about nothing else");
}

#[cfg(windows)]
#[test]
fn a_name_with_a_root_and_no_drive_is_on_the_drive_of_the_folder_the_command_was_run_in() {
    let (found, _) = made_of(r"D:\work", r"type \notes\a.md /notes/b.md \c.txt");
    assert_eq!(found, [r"D:\notes\a.md", r"D:\notes\b.md", r"D:\c.txt", r"D:\work"], "the drive of the folder, in the order of the words");
    let (found, _) = made_of(r"C:\", r"type \a.md");
    assert_eq!(found, [r"C:\a.md", r"C:\"], "a folder that is the root of a drive");
}

#[cfg(windows)]
#[test]
fn a_name_with_a_drive_and_a_root_is_whole_in_either_separator_and_any_case_of_the_letter() {
    let (found, asked) = made_of(r"C:\work", r"type D:\a.md d:/b.md C:\ c:\sub\..\c.md");
    assert_eq!(found, [r"D:\a.md", r"d:\b.md", r"C:\", r"c:\c.md", r"C:\work"]);
    assert_eq!(asked, found, "each is asked about once, as it is spelled");
}

#[cfg(windows)]
#[test]
fn a_drive_alone_or_with_a_dot_is_no_name_of_a_path() {
    let (found, _) = made_of(r"C:\work", r"D: C: cd D: E:. F:..");
    assert_eq!(found, [r"C:\work"], "the switch of drive that a shell is given by a letter and a colon names no place of its own");
}

/// The ordinary names of a line, which the drive of the folder does not change: they are as they were on every system.
#[test]
fn an_ordinary_line_is_read_as_it_was_and_each_name_is_asked_about_once() {
    use crate::testkit::{spelled_as_unix, whole};
    let line = format!("cat notes.txt ../b.md ./sub/c.md {}", whole("/tmp/d.md"));
    let (found, asked) = made_of(&whole("/work/app"), &line);
    let said: Vec<String> = found.iter().map(|path| spelled_as_unix(path)).collect();
    assert_eq!(said, ["/work/app/notes.txt", "/work/b.md", "/work/app/sub/c.md", "/tmp/d.md", "/work/app"]);
    assert_eq!(asked, found);
}
