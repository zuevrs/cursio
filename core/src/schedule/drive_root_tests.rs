//! The folder to look in for a glob that begins at the root of a drive (`D:/*.csv`, as the scheduler makes it from `D:\*.csv`): it is `D:/`, the root. `D:`
//! is the folder that a program of the drive D is in (Windows keeps a folder for each drive), so the files of the root were never looked at and
//! what is in that folder was walked under names (`D:name`) that no glob names.

use super::*;

#[cfg(windows)]
#[test]
fn the_folder_of_a_glob_at_the_root_of_a_drive_is_the_root_and_not_the_drive() {
    assert_eq!(glob_folder("C:/*.log"), "C:/");
    assert_eq!(glob_folder("d:/*.csv"), "d:/");
    assert_eq!(glob_folder("C:/a.log"), "C:/");
    assert_eq!(glob_folder("Z:/?.log"), "Z:/");
    // Below the root the folder is as it was: what is before the last slash.
    assert_eq!(glob_folder("C:/work/*.log"), "C:/work");
    assert_eq!(glob_folder("C:/work/**/*.log"), "C:/work");
    assert_eq!(glob_folder("C:/a/b/c.txt"), "C:/a/b");
}

#[cfg(windows)]
#[test]
fn what_is_not_a_drive_is_not_made_a_root() {
    // A letter and a colon later in the glob, two letters, a digit, a name that is a folder of its own, and the root of a share.
    assert_eq!(glob_folder("src/C:/*.log"), "src/C:");
    assert_eq!(glob_folder("CD:/*.log"), "CD:");
    assert_eq!(glob_folder("1:/*.log"), "1:");
    assert_eq!(glob_folder("//server/share/*.log"), "//server/share");
    assert_eq!(glob_folder("/*.log"), "/");
    assert_eq!(glob_folder("*.log"), "");
    assert_eq!(glob_folder("C:*.log"), "");
}

/// What a Unix does with the same words: `C:` is a name like any other there, and the folder is as it was.
#[cfg(not(windows))]
#[test]
fn on_a_unix_a_letter_and_a_colon_before_a_slash_is_a_folder_of_that_name() {
    assert_eq!(glob_folder("C:/*.log"), "C:");
    assert_eq!(glob_folder("C:/work/*.log"), "C:/work");
    assert_eq!(glob_folder("/*.log"), "/");
    assert_eq!(glob_folder("*.log"), "");
}
