//! `disk::git` looks for git in the folders named from the root only (`fix102_security_inbound`, s7).

use super::git_in;
use crate::testkit::scratch::Scratch;

#[cfg(unix)]
#[test]
fn a_git_in_a_folder_that_is_not_named_from_the_root_is_not_the_git_that_runs() {
    let scratch = Scratch::new("disk-git-relative");
    let folder = scratch.create().to_path_buf();
    let _ = crate::testkit::stage::executable(&folder.join("git"), "#!/bin/sh\nexit 0\n");
    let near = crate::testkit::relative_way::from_here(&folder);
    assert!(near.join("git").is_file(), "the way {near:?} must reach the stand-in");
    // The entries that mean "the folder I am in" (an empty one, `.`, a way from here) are no place: what is found is the real git of the
    // system, by a way from the root, or nothing on a machine that has none.
    let path = format!("{}::.:node_modules/.bin", near.display());
    let found = git_in(&path, "");
    if let Some(git) = &found {
        assert!(git.is_absolute() && !git.starts_with(&near), "{found:?}");
    }
    // Named from the root, the same folder is a place, and the first.
    assert_eq!(git_in(&folder.display().to_string(), ""), Some(folder.join("git")));
    // A home that is relative makes no place of its own either.
    let found = git_in("", "relative/home");
    if let Some(git) = &found {
        assert!(git.is_absolute(), "{found:?}");
    }
}

#[cfg(windows)]
#[test]
fn a_git_on_windows_is_the_file_with_an_ending_that_the_system_runs_and_a_file_with_none_is_no_program() {
    let scratch = Scratch::new("disk-git-windows");
    let folder = scratch.create().to_path_buf();
    // A file that has no ending is no program there, whatever it is called.
    std::fs::write(folder.join("git"), "not a program").unwrap();
    let found = git_in(&folder.display().to_string(), "");
    assert_ne!(found, Some(folder.join("git")), "{found:?}");
    // With the ending that the system runs it is the first place, the folder being named from the root.
    std::fs::write(folder.join("git.exe"), "a stand-in").unwrap();
    assert_eq!(git_in(&folder.display().to_string(), ""), Some(folder.join("git.exe")));
}

#[cfg(windows)]
#[test]
fn a_folder_that_is_not_named_from_a_drive_is_not_the_git_that_runs_on_windows() {
    let scratch = Scratch::new("disk-git-relative-windows");
    let folder = scratch.create().to_path_buf();
    std::fs::write(folder.join("git.exe"), "a stand-in").unwrap();
    let whole = folder.display().to_string();
    assert_eq!(whole.as_bytes().get(1), Some(&b':'), "a folder named from a drive: {whole}");
    // The entries that mean "the folder I am in" (an empty one, `.`, a way from here) and the one that names the folder from the root of the drive in use with no drive
    // in front of it are no place: on Windows there is no real git to be found by the fixed places of a Unix, so nothing is found at all.
    let rooted = &whole[2..];
    let path = ["", ".", "node_modules\\.bin", rooted].join(";");
    assert_eq!(git_in(&path, ""), None);
    // Named from the drive, the same folder is a place, and the first.
    assert_eq!(git_in(&whole, ""), Some(folder.join("git.exe")));
    // A home that is relative makes no place of its own either.
    assert_eq!(git_in("", "relative\\home"), None);
}