//! The hunks that a person takes back (`Undo`, `revert_hunk`, `revert_turn_hunks`) write the person's OWN work, so a disk that fills up
//! half way, a size limit or a file that is read only must leave the file as it was: whole, bytes compared, with no piece beside it,
//! and the line that tells the person says what happened in words. The limit is the child's (`kit::run_child`), so no other test meets it.

#[cfg(unix)]
use super::*;
#[cfg(unix)]
use crate::atomic_file::kit;
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt as _;

#[cfg(unix)]
fn path_of(test: &str) -> String {
    format!("chat_tools::disk_failure_tests::{test}")
}

#[cfg(unix)]
fn names_in(dir: &std::path::Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir).unwrap().flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect();
    names.sort();
    names
}

/// A file of about 75 KB of lines that are each their own, so that a hunk finds its place once.
#[cfg(unix)]
fn big_file(changed: &str) -> String {
    let mut text = String::new();
    for line in 0..3_000 {
        text.push_str(&format!("let value_{line} = {line};\n"));
    }
    text.push_str(changed);
    text.push('\n');
    text
}

/// The hunk that takes `after` back to `before`, as the hunk of the turn that wrote `after` says it.
#[cfg(unix)]
fn hunk(path: &str, before: &str, after: &str) -> ToolHunk {
    ToolHunk {
        index: 0,
        path: Some(path.into()),
        skipped_before: None,
        added: 1,
        removed: 1,
        lines: vec![Detail::Removed(before.into()), Detail::Added(after.into())],
        starts: None,
        made: false,
    }
}

#[cfg(unix)]
#[test]
fn a_hunk_taken_back_is_written_whole_with_the_mode_of_the_file_and_no_piece_beside_it() {
    let dir = kit::folder("hunk-whole");
    let file = dir.join("big.rs");
    std::fs::write(&file, big_file("let after = 1;")).unwrap();
    std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o750)).unwrap();

    let path = revert_hunk(&dir, None, &hunk("big.rs", "let before = 1;", "let after = 1;")).unwrap();
    assert_eq!(path, dir.join("big.rs"));
    assert_eq!(std::fs::read_to_string(&file).unwrap(), big_file("let before = 1;"));
    assert_eq!(std::fs::metadata(&file).unwrap().permissions().mode() & 0o7777, 0o750, "the file keeps its mode");
    assert_eq!(names_in(&dir), ["big.rs"], "no piece is left");
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn a_hunk_that_a_size_limit_cuts_leaves_the_file_whole_and_says_so_in_words_for_each_way_in() {
    if let Some(dir) = kit::child_folder() {
        let file = dir.join("big.rs");
        let old = big_file("let after = 1;");
        std::fs::write(&file, &old).unwrap();
        kit::limit_files_to(16 * 1024);

        let one = hunk("big.rs", "let before = 1;", "let after = 1;");
        let error = revert_hunk(&dir, None, &one).expect_err("the write is cut by the limit");
        assert_eq!(error, "Writing big.rs failed: file too large");
        assert!(std::fs::read_to_string(&file).unwrap() == old, "a hunk that was cut leaves the file whole");
        assert_eq!(names_in(&dir), ["big.rs"], "no piece is left");

        // Applying it forwards is the same write.
        let forward = hunk("big.rs", "let after = 1;", "let before = 1;");
        let error = apply_hunk(&dir, None, &forward, false).expect_err("the write is cut by the limit");
        assert_eq!(error, "Writing big.rs failed: file too large");
        assert!(std::fs::read_to_string(&file).unwrap() == old);

        // A whole turn: the error names the file, and the file is as it was.
        let turn = vec![(None, one.clone())];
        let error = revert_turn_hunks(&dir, &turn).expect_err("the write is cut by the limit");
        assert_eq!(error, "Writing big.rs failed: file too large");
        assert!(std::fs::read_to_string(&file).unwrap() == old);

        // Taking back what can be taken back writes nothing that is cut, and counts nothing that was not written.
        assert_eq!(revert_nonconflicting_turn_hunks(&dir, &turn), 0);
        assert!(std::fs::read_to_string(&file).unwrap() == old);
        assert_eq!(names_in(&dir), ["big.rs"], "no piece is left after any of them");
        return;
    }
    let dir = kit::folder("hunk-fsize");
    kit::run_child_to_pass(&path_of("a_hunk_that_a_size_limit_cuts_leaves_the_file_whole_and_says_so_in_words_for_each_way_in"), &dir);
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn a_file_that_is_read_only_is_refused_in_words_and_is_as_it_was_in_mode_and_bytes() {
    // Root is stopped by no mode.
    // SAFETY: geteuid takes nothing and cannot fail.
    if unsafe { libc::geteuid() } == 0 {
        return;
    }
    let dir = kit::folder("hunk-read-only");
    let file = dir.join("keep.rs");
    let old = big_file("let after = 1;");
    std::fs::write(&file, &old).unwrap();
    std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o444)).unwrap();

    let one = hunk("keep.rs", "let before = 1;", "let after = 1;");
    let denied = crate::io_words::why(&std::io::Error::from(std::io::ErrorKind::PermissionDenied));
    for result in [revert_hunk(&dir, None, &one).map(|_| 1usize), revert_turn_hunks(&dir, &[(None, one.clone())])] {
        assert_eq!(result.expect_err("a read-only file is not written"), format!("Writing keep.rs failed: {denied}"));
    }
    assert_eq!(revert_nonconflicting_turn_hunks(&dir, &[(None, one)]), 0);
    assert!(std::fs::read_to_string(&file).unwrap() == old, "the bytes are as they were");
    assert_eq!(std::fs::metadata(&file).unwrap().permissions().mode() & 0o7777, 0o444, "so is the mode");
    assert_eq!(names_in(&dir), ["keep.rs"], "no piece is left");
    let _ = std::fs::remove_dir_all(&dir);
}
