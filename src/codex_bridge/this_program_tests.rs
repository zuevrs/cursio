//! The guard of `open` that refuses to run this very program as the Codex to ask (b142). `std::env::current_exe()` is not made canonical:
//! on a Mac Computer it is the link `~/.cursio/bin/current` that was run, while the other side is the file that a link points to
//! (`cursio-<build>`), so the two were never equal there. The links of these tests are made in a folder of their own.

#[cfg(unix)]
use super::*;
#[cfg(unix)]
use crate::os_fs::symlink;

/// A folder of the test's own, made canonical, with a program staged in it (whole, by a rename: it can be run the moment it is there).
#[cfg(unix)]
fn folder_with_a_program(name: &str) -> (PathBuf, PathBuf) {
    let dir = std::env::temp_dir().join(format!("cursio-this-program-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let dir = crate::os_fs::canonical(&dir).unwrap();
    let program = crate::testkit::stage::executable(&dir.join("cursio-abc123"), "#!/bin/sh\nexit 0\n");
    (dir, program)
}

#[cfg(unix)]
fn text(path: &Path) -> &str {
    path.to_str().expect("a path of text")
}

#[cfg(unix)]
#[test]
fn a_program_is_this_one_when_the_link_that_was_run_and_the_file_it_points_to_are_the_same_file() {
    let (dir, file) = folder_with_a_program("links");
    let current = dir.join("current");
    symlink(&file, &current).unwrap();
    let again = dir.join("again");
    symlink(&current, &again).unwrap();

    // `current_exe()` is the link, and the program that was asked for is the file: the case that the guard never caught.
    assert!(is_this_program(&current, text(&file)), "this is the link, the program is the file");
    assert!(is_this_program(&file, text(&current)), "this is the file, the program is the link");
    assert!(is_this_program(&current, text(&again)), "two links to the same file");
    assert!(is_this_program(&file, text(&file)), "the same path");
    assert!(is_this_program(&current, text(&current)), "the same link");
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn a_program_that_is_another_file_or_is_not_there_is_not_this_one_and_nothing_is_claimed() {
    let (dir, file) = folder_with_a_program("others");
    let current = dir.join("current");
    symlink(&file, &current).unwrap();
    // The same words in another file are another program.
    let other = crate::testkit::stage::executable(&dir.join("codex"), "#!/bin/sh\nexit 0\n");
    assert!(!is_this_program(&current, text(&other)));
    assert!(!is_this_program(&file, text(&other)));
    // What cannot be made canonical (not there, a link that leads nowhere) is not claimed, on either side.
    let nowhere = dir.join("nowhere");
    let broken = dir.join("broken");
    symlink(&nowhere, &broken).unwrap();
    assert!(!is_this_program(&current, text(&nowhere)));
    assert!(!is_this_program(&current, text(&broken)));
    assert!(!is_this_program(&nowhere, text(&file)), "this program's own path cannot be read");
    assert!(!is_this_program(&broken, text(&file)));
    assert!(!is_this_program(&current, ""));
    assert!(!is_this_program(&current, "codex-that-is-nowhere-b142"));
    let _ = std::fs::remove_dir_all(&dir);
}
