//! A link in the listing of a folder (`disk::list_with`, `Entry::link`): a symbolic link, and on Windows a junction, is listed as what it is and is not followed, so a link to a
//! folder is no folder in the listing and nothing else is a link. The row of the Files panel is marked by this.

use super::*;
use crate::testkit::odd::Odd;

/// What the listing of `dir` says of the entry `name`: whether it is a folder, and whether it is a link (none when it is not listed).
fn said_of(dir: &Path, name: &str) -> Option<(bool, bool)> {
    list(dir).entries.iter().find(|entry| entry.name == name).map(|entry| (entry.dir, entry.link))
}

#[test]
fn a_link_to_a_folder_is_listed_as_a_link_that_is_no_folder_and_nothing_else_is_a_link() {
    let odd = Odd::new("disk-link-folder");
    let project = odd.project();
    std::fs::create_dir_all(project.join("real").join("inside")).unwrap();
    std::fs::write(project.join("a.txt"), "x").unwrap();
    // A junction on Windows, which asks for no right, and a symbolic link elsewhere: the system calls both a link.
    if !odd.link(&project.join("real"), &project.join("to-real")) {
        return;
    }
    assert_eq!(said_of(&project, "real"), Some((true, false)), "a folder is a folder and no link");
    assert_eq!(said_of(&project, "a.txt"), Some((false, false)), "a file is no link");
    assert_eq!(said_of(&project, "to-real"), Some((false, true)), "a link to a folder is not followed: it is no folder, and it says it is a link");
    // It stands where a file does, after the folders.
    let names: Vec<String> = list(&project).entries.into_iter().map(|entry| entry.name).collect();
    let at = |name: &str| names.iter().position(|listed| listed == name).unwrap_or_else(|| panic!("{name} is listed: {names:?}"));
    assert!(at("real") < at("a.txt") && at("a.txt") < at("to-real"), "{names:?}");
    // A link whose end is gone is a link still: the row says what the system says, and not what the end of it is.
    std::fs::remove_dir_all(project.join("real")).unwrap();
    assert_eq!(said_of(&project, "to-real"), Some((false, true)));
    assert_eq!(said_of(&project, "real"), None);
}

#[test]
fn a_link_to_a_file_is_a_link_too() {
    let odd = Odd::new("disk-link-file");
    let project = odd.project();
    std::fs::write(project.join("real.txt"), "x").unwrap();
    // Windows makes a link to a file only where Developer Mode is on or the account is an administrator: there this test says so and is left undone.
    if !odd.link(&project.join("real.txt"), &project.join("to-real.txt")) {
        return;
    }
    assert_eq!(said_of(&project, "real.txt"), Some((false, false)));
    assert_eq!(said_of(&project, "to-real.txt"), Some((false, true)));
}
