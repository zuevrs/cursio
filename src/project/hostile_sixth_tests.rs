//! The fourth pass of the audit `night_hostile_sessions`, the row of a path that a listing writes (`listed_path`: what `cursio project read` and
//! `cursio project files FOLDER` tell an agent a file is called). A part of a real path that is not text (half of a pair of UTF-16 letters in a
//! Windows name, bytes of no letter in a Unix one) came out of the listing with the part left out, so that a file in a folder like that was named
//! as if it lay in the folder above.

use super::*;
use crate::testkit::scratch::Scratch;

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

#[test]
fn a_file_in_a_folder_whose_name_is_not_text_is_listed_under_that_folder_and_not_as_a_file_of_the_folder_above() {
    let scratch = Scratch::new("listed-not-text");
    let root = crate::os_fs::canonical(scratch.create()).unwrap();
    let folder = root.join(not_text());
    // A disk that does not let a name like that be made (a Mac's) has no such folder.
    if std::fs::create_dir_all(&folder).is_err() {
        return;
    }
    std::fs::write(folder.join("x.txt"), "inside\n").unwrap();
    std::fs::write(root.join("x.txt"), "top\n").unwrap();
    let inner = listed_path(&root, &crate::os_fs::canonical(&folder.join("x.txt")).unwrap());
    let top = listed_path(&root, &crate::os_fs::canonical(&root.join("x.txt")).unwrap());
    assert_eq!(top, "x.txt");
    assert_ne!(inner, top, "two files that are two files are not one path: {inner:?}");
    let parts: Vec<&str> = inner.split('/').collect();
    assert_eq!(parts.len(), 2, "the folder is a part of the path: {inner:?}");
    assert_eq!(parts[1], "x.txt");
    assert_eq!(parts[0], folder.file_name().unwrap().to_string_lossy(), "the folder is named by its lossy form, as the layout names one");
}

#[test]
fn the_listed_path_of_a_name_that_is_text_is_as_it_was() {
    let scratch = Scratch::new("listed-text");
    let root = crate::os_fs::canonical(scratch.create()).unwrap();
    std::fs::create_dir_all(root.join("папка с пробелом")).unwrap();
    std::fs::write(root.join("папка с пробелом").join("файл.txt"), "x\n").unwrap();
    let real = crate::os_fs::canonical(&root.join("папка с пробелом").join("файл.txt")).unwrap();
    assert_eq!(listed_path(&root, &real), "папка с пробелом/файл.txt");
}
