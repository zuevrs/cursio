//! `cursio project` for a project whose folder is not text: a part of its path that is not (half of a pair of UTF-16 letters in a Windows name, bytes of no letter in a Unix one) made the
//! JSON that a verb tells a program panic, for `serde` writes no path that is not UTF-8 and `json!` unwraps what it cannot write. The folder is told in its lossy form, as the layout
//! writes one (`config::folder_as_text`).

use super::notes::{self, Author};
use super::*;
use crate::testkit::scratch;

/// A name that is not text: half of a pair of UTF-16 letters where a Windows has one (its names are 16-bit), bytes of no letter where a Unix has.
fn not_text() -> std::ffi::OsString {
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStringExt as _;
        std::ffi::OsString::from_wide(&[0x68, 0xD800, 0x69])
    }
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStringExt as _;
        std::ffi::OsString::from_vec(b"h\xff\xfei".to_vec())
    }
}

/// The folder of a project that is not text, and what a program is told it is.
fn folder_that_is_not_text() -> (PathBuf, String) {
    let root = Path::new("/work").join(not_text());
    let told = root.to_string_lossy().into_owned();
    (root, told)
}

#[test]
fn the_notes_of_a_project_whose_folder_is_not_text_are_read_and_added_to_and_the_folder_is_told_in_its_lossy_form() {
    let data = scratch::fresh("project-notes-not-text");
    let (project, told) = folder_that_is_not_text();
    let none = notes::read_said(&data, &project).expect("no notes is an answer");
    assert_eq!(none.json["root"], told.as_str());
    let added = notes::add_said(&data, &project, &["decided".to_string()], Author::Manager).expect("added");
    assert_eq!(added.json["root"], told.as_str());
    let read = notes::read_said(&data, &project).expect("read");
    assert_eq!(read.json["root"], told.as_str());
    assert!(read.text.contains("decided"), "{}", read.text);
}

#[test]
fn the_listing_of_a_folder_whose_name_is_not_text_tells_the_folder_in_its_lossy_form() {
    let (root, told) = folder_that_is_not_text();
    let (said, json) = folder(&root, &["a.txt".to_string()], "", 10, true).expect("a listing");
    assert!(json, "the program asked for JSON");
    assert_eq!(said.json["root"], told.as_str());
    assert!(said.text.contains("a.txt"), "{}", said.text);
}
