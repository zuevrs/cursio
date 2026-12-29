//! The files of the library (a prompt, a skill, the list of servers), when the person keeps their dotfiles in a repository and a file is
//! a link into it: it is a link after the library is written again, and the file that it points at has what was written.

use super::*;
use crate::atomic_file::kit;

#[cfg(unix)]
#[test]
fn a_link_at_a_file_of_the_library_stays_a_link_whether_the_file_is_private_or_not() {
    let dir = kit::folder("library-links");
    for (name, private) in [("mcp.toml", true), ("prompts/review.md", false)] {
        let file = dir.join("library").join(name);
        kit::links_stay_links(&file, b"older\n", || {
            let _ = write_atomic(&file, b"what is written now\n", private);
        });
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn a_file_that_the_library_writes_again_through_a_link_has_the_mode_that_was_asked_for() {
    #[cfg(unix)]
    use std::os::unix::fs::PermissionsExt as _;
    let dir = kit::folder("library-links-mode");
    let theirs = dir.join("dotfiles").join("mcp.toml");
    std::fs::create_dir_all(theirs.parent().unwrap()).unwrap();
    std::fs::write(&theirs, "older\n").unwrap();
    std::os::unix::fs::symlink(&theirs, dir.join("mcp.toml")).unwrap();
    write_atomic(&dir.join("mcp.toml"), b"now\n", true).unwrap();
    assert_eq!(std::fs::metadata(&theirs).unwrap().permissions().mode() & 0o777, 0o600);
    assert_eq!(std::fs::read_to_string(dir.join("mcp.toml")).unwrap(), "now\n");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_file_with_no_folder_is_told_so_and_a_folder_where_a_file_should_be_is_told_as_one() {
    let dir = kit::folder("library-links-errors");
    assert!(write_atomic(Path::new("/"), b"x", false).is_err());
    let error = write_atomic(&dir, b"x", false).unwrap_err();
    assert!(error.contains("it is a folder, not a file"), "{error}");
    let _ = std::fs::remove_dir_all(&dir);
}
